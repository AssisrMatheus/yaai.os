package os.yaai.tv

import android.app.Activity
import android.app.AlertDialog
import org.json.JSONArray

// screen: docs/screens/tv-queue.screen.md
internal class QueueMenu(
    private val host: Activity,
    private val send: (String, Long, Int) -> Unit
) {
    private var sheet: AlertDialog? = null
    private var focus: Long? = null

    fun dismiss() {
        sheet?.dismiss()
        sheet = null
        focus = null
    }

    fun show(rows: JSONArray) {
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
            val title = item.getString("title")
            android.text.SpannableString("$title\n$detail").apply {
                setSpan(android.text.style.RelativeSizeSpan(0.85f), title.length + 1, length, 0)
            }
        }
        val selected = items.indexOfFirst { it.getBoolean("selected") }
        val target = items.indexOfFirst { it.getLong("entry") == focus }.takeIf { it >= 0 } ?: selected
        val surface = menu.checkedChoices(names.toTypedArray(), selected) { dialog, index ->
            dialog.dismiss()
            val item = items[index]
            val entry = item.getLong("entry")
            focus = entry
            val actions = buildList {
                add(R.string.play)
                if (index > 0) add(R.string.queue_up)
                if (index < items.lastIndex) add(R.string.queue_down)
                add(R.string.queue_remove)
            }
            sheet = AlertDialog.Builder(host).setTitle(item.getString("title"))
                .choices(actions.map { host.getString(it) }.toTypedArray()) { _, choice ->
                    when (actions[choice]) {
                        R.string.play -> send("play", entry, index)
                        R.string.queue_up -> send("move", entry, index - 1)
                        R.string.queue_down -> send("move", entry, index + 1)
                        R.string.queue_remove -> {
                            focus = items.getOrNull(index + 1)?.getLong("entry") ?: items.getOrNull(index - 1)?.getLong("entry")
                            send("remove", entry, index)
                        }
                    }
                }.setOnCancelListener { show(rows) }.show().anchorTo(Anchor.QUEUE)
        }.show().anchorTo(Anchor.QUEUE)
        surface.listView.restoreRow(target.coerceAtLeast(0))
        sheet = surface
    }
}
