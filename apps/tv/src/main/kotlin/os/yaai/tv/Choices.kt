package os.yaai.tv

import android.app.AlertDialog
import android.content.Context
import android.content.DialogInterface
import android.view.View
import android.view.ViewGroup
import android.view.ViewTreeObserver
import android.widget.ArrayAdapter
import android.widget.ListView

// screen: docs/screens/tv-home.screen.md#typography
internal fun AlertDialog.Builder.choices(
    labels: Array<out CharSequence>, select: DialogInterface.OnClickListener
): AlertDialog.Builder = setAdapter(ChoiceRows(context, R.layout.choice, labels), select)

internal fun AlertDialog.Builder.checkedChoices(
    labels: Array<out CharSequence>, selected: Int, select: DialogInterface.OnClickListener
): AlertDialog.Builder = setSingleChoiceItems(
    ChoiceRows(context, R.layout.checked_choice, labels), selected, select
)

// Android hides selectedItemPosition in touch mode until the window owns focus.
internal fun ListView.restoreRow(row: Int) {
    (adapter as? ChoiceRows)?.restore = row
    setSelection(row)
}

// Android restores touch mode across activities. Give the remote a target on first layout.
internal class ChoiceRows(context: Context, layout: Int, labels: Array<out CharSequence>) :
    ArrayAdapter<CharSequence>(context, layout, 0, labels.toMutableList()) {
    var restore: Int? = null
    private var opened = false

    override fun getView(position: Int, convertView: View?, parent: ViewGroup): View {
        if (!opened && parent is ListView) {
            opened = true
            parent.post {
                if (!parent.isAttachedToWindow) return@post
                if (parent.hasWindowFocus()) focus(parent)
                else parent.viewTreeObserver.addOnWindowFocusChangeListener(
                    object : ViewTreeObserver.OnWindowFocusChangeListener {
                        override fun onWindowFocusChanged(hasFocus: Boolean) {
                            if (!hasFocus) return
                            parent.viewTreeObserver.removeOnWindowFocusChangeListener(this)
                            focus(parent)
                        }
                    }
                )
            }
        }
        return super.getView(position, convertView, parent)
    }

    private fun focus(list: ListView) {
        if (!list.isInTouchMode || list.count == 0) return
        val row = restore ?: list.checkedItemPosition.takeIf { it >= 0 }
            ?: list.selectedItemPosition.coerceAtLeast(0)
        list.requestFocusFromTouch()
        list.setSelection(row.coerceIn(0, list.count - 1))
    }
}

// screen: docs/screens/tv-home.screen.md#queue
internal fun ListView.appendChoice(label: String) {
    (adapter as? ChoiceRows)?.add(label)
}

// spec: docs/architecture/vision.md#anchoring-choices
internal enum class Anchor { COLLECTION, QUEUE, TRANSPORT }

internal fun AlertDialog.anchorTo(anchor: Anchor, scale: Float = 1f): AlertDialog {
    val frame = window ?: return this
    val metrics = context.resources.displayMetrics
    val transport = anchor == Anchor.TRANSPORT
    val gravity = when (anchor) {
        Anchor.COLLECTION -> android.view.Gravity.START or android.view.Gravity.CENTER_VERTICAL
        Anchor.QUEUE -> android.view.Gravity.END or android.view.Gravity.CENTER_VERTICAL
        Anchor.TRANSPORT -> android.view.Gravity.END or android.view.Gravity.BOTTOM
    }
    val fraction = when (anchor) {
        Anchor.COLLECTION -> 0.38f
        Anchor.QUEUE -> 0.51f
        Anchor.TRANSPORT -> 0.42f
    }
    val limit = (metrics.heightPixels * if (transport) 0.62f else 0.86f).toInt()
    frame.attributes = frame.attributes.apply {
        this.gravity = gravity
        x = (metrics.widthPixels * 0.043f).toInt()
        y = if (transport) (metrics.heightPixels * 0.22f).toInt() else 0
        dimAmount = if (transport) 0.15f else 0.48f
        width = (metrics.widthPixels * fraction * scale).toInt()
        height = ViewGroup.LayoutParams.WRAP_CONTENT
    }
    frame.decorView.addOnLayoutChangeListener { _, _, top, _, bottom, _, _, _, _ ->
        if (bottom - top > limit && frame.attributes.height != limit) {
            frame.setLayout(frame.attributes.width, limit)
        }
    }
    return this
}
