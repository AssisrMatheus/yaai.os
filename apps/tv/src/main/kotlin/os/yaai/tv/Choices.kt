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
private class ChoiceRows(context: Context, layout: Int, labels: Array<out CharSequence>,
    private val values: List<String>? = null) :
    ArrayAdapter<CharSequence>(context, layout, if (values == null) 0 else android.R.id.text1, labels.toMutableList()) {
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
        val row = super.getView(position, convertView, parent)
        if (values != null) {
            val value = values.getOrNull(position)
            row.findViewById<android.widget.TextView>(R.id.setting_value).apply {
                text = value
                visibility = if (value == null) View.GONE else View.VISIBLE
            }
            row.contentDescription = if (value == null) getItem(position)
                else context.getString(R.string.setting_summary, getItem(position), value)
        }
        return row
    }

    private fun focus(list: ListView) {
        if (!list.isInTouchMode || list.count == 0) return
        val row = restore ?: list.checkedItemPosition.takeIf { it >= 0 }
            ?: list.selectedItemPosition.coerceAtLeast(0)
        list.requestFocusFromTouch()
        list.setSelection(row.coerceIn(0, list.count - 1))
    }
}

// screen: docs/screens/tv-home.screen.md#preferences
internal fun AlertDialog.Builder.settingsRows(
    labels: List<String>, values: List<String>, select: DialogInterface.OnClickListener
): AlertDialog.Builder = setAdapter(ChoiceRows(context, R.layout.setting, labels.toTypedArray(), values), select)

// screen: docs/screens/tv-home.screen.md#queue
internal fun ListView.appendChoice(label: String) {
    (adapter as? ChoiceRows)?.add(label)
}
