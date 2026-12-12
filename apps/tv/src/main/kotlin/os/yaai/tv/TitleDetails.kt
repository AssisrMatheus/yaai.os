package os.yaai.tv

import android.app.Activity
import android.app.AlertDialog
import android.text.format.DateUtils
import android.view.View
import android.widget.Button
import android.widget.ImageView
import android.widget.TextView
import org.json.JSONObject

// screen: docs/screens/tv-home.screen.md#queue
// spec: docs/specs/tv-library.spec.md#browse
internal fun Activity.titleDetails(card: Button, fields: JSONObject, multiple: Boolean, act: (Boolean) -> Unit): AlertDialog {
    val header = layoutInflater.inflate(R.layout.title_details, null)
    val title = card.getTag(R.id.detail_title) as? String ?: card.text.lineSequence().first()
    header.findViewById<TextView>(R.id.detail_title).text = title
    val duration = fields.optLong("seconds")
    val labels = card.getTag(R.id.detail_context_labels) as? String
    val context = (labels?.lineSequence() ?: card.text.lineSequence().drop(1)).filter { it.isNotBlank() }.toMutableList()
    if (duration > 0) context.add(DateUtils.formatElapsedTime(duration))
    header.findViewById<TextView>(R.id.detail_context).apply {
        text = context.joinToString(" · ")
        if (text.isEmpty()) visibility = View.GONE
    }
    val picture = (card.compoundDrawables[1] as? TileArt)?.bitmap
    header.findViewById<ImageView>(R.id.detail_image).apply {
        if (picture == null) visibility = View.GONE
        else {
            setImageBitmap(picture)
            background = getDrawable(R.drawable.control)
            clipToOutline = true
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
    }
    val panel = AlertDialog.Builder(this).setCustomTitle(header)
        .choices(actions.toTypedArray()) { _, index ->
            if (index == 0 || (index == 1 && playable)) act(index != 0)
            else AlertDialog.Builder(this).setTitle(title).setMessage(summary)
                .setPositiveButton(android.R.string.ok, null)
                .setOnDismissListener { if (!isFinishing && !isDestroyed && card.isAttachedToWindow && card.isSelected) titleDetails(card, fields, multiple, act) }
                .show()
        }.show()
    preview.post {
        val layout = preview.layout ?: return@post
        if (panel.isShowing && (0 until layout.lineCount).any { layout.getEllipsisCount(it) > 0 }) {
            panel.listView.appendChoice(getString(R.string.read_synopsis))
        }
    }
    return panel
}
