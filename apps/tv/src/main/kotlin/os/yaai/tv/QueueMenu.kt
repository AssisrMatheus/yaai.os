package os.yaai.tv

import android.app.Activity
import android.app.AlertDialog
import org.json.JSONArray
import android.view.View
import android.view.ViewGroup
import android.widget.BaseAdapter
import android.widget.ImageView
import android.widget.TextView

// screen: docs/screens/tv-queue.screen.md
internal class QueueMenu(
    private val host: Activity,
    private val artwork: (Long, ImageView) -> Unit,
    private val scale: () -> Float,
    private val history: (String, String) -> Unit,
    private val send: (String, Long, Int) -> Unit
) {
    private var sheet: AlertDialog? = null
    private var focus: Long? = null

    fun dismiss() {
        sheet?.dismiss()
        sheet = null
        focus = null
    }

    // screen: docs/screens/youtube-home.screen.md#behaviours
    fun show(rows: JSONArray, dearrow: Boolean) {
        sheet?.dismiss()
        val menu = AlertDialog.Builder(host).setTitle(R.string.queue)
        val items = List(rows.length()) { rows.getJSONObject(it) }
        if (items.isEmpty()) {
            sheet = menu.setMessage(R.string.queue_empty).setPositiveButton(android.R.string.ok, null).show().anchorTo(Anchor.QUEUE)
            return
        }
        val names = items.map { item ->
            val source = when (item.optString("provider")) {
                "plex" -> R.string.plex
                "jellyfin" -> R.string.jellyfin
                "youtube" -> R.string.youtube
                else -> R.string.queue_failed
            }
            val detail = listOfNotNull(host.getString(source),
                host.getString(R.string.queue_failed).takeIf { item.getBoolean("failed") }).joinToString(host.getString(R.string.metadata_separator))
            item.recordingTitle(dearrow && source == R.string.youtube) to detail
        }
        val selected = items.indexOfFirst { it.getBoolean("selected") }
        val target = items.indexOfFirst { it.getLong("entry") == focus }.takeIf { it >= 0 } ?: selected
        val adapter = object : BaseAdapter() {
            override fun getCount() = items.size
            override fun getItem(position: Int) = items[position]
            override fun getItemId(position: Int) = items[position].getLong("entry")
            override fun hasStableIds() = true
            override fun getView(position: Int, convertView: View?, parent: ViewGroup): View {
                val row = convertView ?: host.layoutInflater.inflate(R.layout.playback_choice, parent, false).apply {
                    layoutParams.width = ViewGroup.LayoutParams.MATCH_PARENT
                    layoutParams.height = (86 * resources.displayMetrics.density * scale()).toInt()
                    isClickable = false
                    isFocusable = false
                }
                val (title, detail) = names[position]
                row.findViewById<TextView>(R.id.playbackChoiceTitle).apply {
                    text = title
                    textSize = 17 * scale()
                }
                row.findViewById<TextView>(R.id.playbackChoiceDetail).apply {
                    text = detail
                    textSize = 14 * scale()
                }
                row.findViewById<View>(R.id.occurrenceMark).visibility = if (position == selected) View.VISIBLE else View.GONE
                if (row.tag != getItemId(position)) {
                    row.tag = getItemId(position)
                    artwork(getItemId(position), row.findViewById(R.id.playbackChoiceImage))
                }
                return row
            }
        }
        val surface = menu.setSingleChoiceItems(adapter, selected) { dialog, index ->
            dialog.dismiss()
            val item = items[index]
            val entry = item.getLong("entry")
            val video = item.opt("video") as? String
            focus = entry
            val actions = buildList {
                add(R.string.play)
                if (index > 0) add(R.string.queue_up)
                if (index < items.lastIndex) add(R.string.queue_down)
                add(R.string.queue_remove)
                if (video != null) add(R.string.yt_history_remove)
            }
            sheet = AlertDialog.Builder(host).setTitle(names[index].first)
                .choices(actions.map { host.getString(it) }.toTypedArray()) { _, choice ->
                    when (actions[choice]) {
                        R.string.play -> send("play", entry, index)
                        R.string.yt_history_remove -> if (video != null) history(video, names[index].first)
                        R.string.queue_up -> send("move", entry, index - 1)
                        R.string.queue_down -> send("move", entry, index + 1)
                        R.string.queue_remove -> {
                            focus = items.getOrNull(index + 1)?.getLong("entry") ?: items.getOrNull(index - 1)?.getLong("entry")
                            send("remove", entry, index)
                        }
                    }
                }.setOnCancelListener { show(rows, dearrow) }.show().anchorTo(Anchor.QUEUE)
        }.show().anchorTo(Anchor.QUEUE)
        surface.listView.apply {
            // screen: docs/screens/youtube-home.screen.md#watch-history
            setOnItemLongClickListener { _, _, index, _ ->
                val video = items[index].opt("video") as? String ?: return@setOnItemLongClickListener false
                history(video, names[index].first)
                true
            }
            post {
                if (isAttachedToWindow) {
                    requestFocusFromTouch()
                    setSelection(target.coerceAtLeast(0))
                }
            }
        }
        sheet = surface
    }
}
