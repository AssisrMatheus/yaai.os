package os.yaai.tv

import android.app.Activity
import android.app.AlertDialog
import android.text.format.DateUtils
import android.view.View
import android.widget.Button
import android.widget.ImageView
import android.widget.TextView
import org.json.JSONObject

internal class TitlePage(host: Activity) : android.app.Dialog(host, R.style.vision) {
    val listView get() = findViewById<android.widget.ListView>(R.id.detail_actions)
}

// screen: docs/screens/tv-home.screen.md#library
internal fun watchedActions(change: (Boolean) -> Unit): Map<Int, () -> Unit> = linkedMapOf(
    R.string.mark_watched to { change(true) },
    R.string.mark_unwatched to { change(false) }
)

// screen: docs/screens/tv-home.screen.md#queue
// spec: docs/specs/tv-library.spec.md#browse
internal fun Activity.titleDetails(card: Button, fields: JSONObject, multiple: Boolean, scale: Float = 1f, still: android.graphics.Bitmap? = null, extra: Map<Int, () -> Unit> = emptyMap(), act: (Boolean) -> Unit): TitlePage {
    val header = layoutInflater.inflate(R.layout.title_details, findViewById(android.R.id.content), false)
    val title = card.getTag(R.id.detail_title) as? String ?: card.text.lineSequence().first()
    val heading = header.findViewById<TextView>(R.id.detail_title).apply { text = title }
    val duration = fields.optLong("seconds")
    val labels = card.getTag(R.id.detail_context_labels) as? String
    val context = (labels?.lineSequence() ?: card.text.lineSequence().drop(1)).filter { it.isNotBlank() }.toMutableList()
    if (duration > 0) context.add(DateUtils.formatElapsedTime(duration))
    val credits = header.findViewById<TextView>(R.id.detail_context).apply {
        text = context.joinToString("\u2003")
        if (text.isEmpty()) visibility = View.GONE
    }
    val picture = still ?: (card.compoundDrawables[1] as? TileArt)?.bitmap
    val wide = picture != null && picture.width >= picture.height * 1.45f
    header.findViewById<HomeBackdrop>(R.id.backdrop).show(picture, wide, false)
    header.findViewById<ImageView>(R.id.detail_image).apply {
        if (picture == null || wide) visibility = View.GONE
        else {
            setImageBitmap(picture)
        }
    }
    val summary = fields.optString("summary")
    val preview = header.findViewById<TextView>(R.id.detail_summary).apply {
        text = summary
        if (text.isBlank()) visibility = View.GONE
    }
    val playable = fields.optBoolean("playable")
    val position = fields.optLong("resume")
    val actions = buildList {
        add(when {
            !playable -> getString(R.string.open_item)
            multiple -> getString(R.string.find_source)
            position > 0 -> getString(R.string.continue_item, DateUtils.formatElapsedTime(position))
            else -> getString(R.string.play)
        })
        if (playable) add(getString(R.string.queue_add))
        extra.keys.forEach { add(getString(it)) }
    }
    for (label in listOf(heading, credits, preview)) {
        label.setTextSize(android.util.TypedValue.COMPLEX_UNIT_PX, label.textSize * scale)
    }
    fun select(index: Int) {
        val action = extra.values.elementAtOrNull(index - (actions.size - extra.size))
        if (action != null) action() else act(index != 0)
    }
    val panel = TitlePage(this)
    panel.setContentView(header)
    panel.setTitle(title)
    panel.listView.adapter = ChoiceRows(this, R.layout.choice, actions.toTypedArray())
    panel.listView.setOnItemClickListener { _, _, index, _ ->
        panel.dismiss()
        select(index)
    }
    panel.show()
    panel.listView.requestFocus()
    header.post {
        if (!panel.isShowing) return@post
        val clipped = heading.clipped() || credits.clipped()
        if (!clipped && !preview.clipped()) return@post
        val label = getString(if (clipped) R.string.full_details else R.string.read_synopsis)
        val list = panel.listView
        list.appendChoice(label)
        // Keep the parent and its selected row alive under the scrollable text.
        list.setOnItemClickListener { _, _, index, _ ->
            if (index < actions.size) {
                panel.dismiss()
                select(index)
            } else {
                val body = if (clipped) listOf(title, credits.text.toString(), summary)
                    .filter { it.isNotBlank() }.joinToString("\n\n") else summary
                val reader = AlertDialog.Builder(this).setTitle(if (clipped) label else title)
                    .setMessage(body).setPositiveButton(android.R.string.ok, null).show()
                panel.setOnDismissListener { reader.dismiss() }
            }
        }
    }
    return panel
}

private fun TextView.clipped(): Boolean {
    val lines = layout ?: return false
    return (0 until lines.lineCount).any { lines.getEllipsisCount(it) > 0 }
}
