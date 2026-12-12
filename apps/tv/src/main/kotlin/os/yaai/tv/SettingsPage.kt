package os.yaai.tv

import android.app.Activity
import android.view.View
import android.view.ViewGroup
import android.widget.BaseAdapter
import android.widget.ImageView
import android.widget.ListView
import android.widget.TextView

// screen: docs/screens/tv-settings.screen.md
internal data class SettingRow(val title: String, val value: String? = null, val icon: Int = R.drawable.player_equalizer, val opens: Boolean = false)

// A single full-screen destination. Child lists replace the reading column in place.
internal class SettingsPage(private val host: Activity) {
    private val root = host.layoutInflater.inflate(R.layout.settings_page, host.findViewById(android.R.id.content), false)
    private val heading = root.findViewById<TextView>(R.id.setting_heading)
    private val art = root.findViewById<ImageView>(R.id.setting_art)
    private val list = root.findViewById<ListView>(R.id.setting_rows)
    private val home = host.findViewById<View>(R.id.home_root)
    private var back: () -> Unit = {}

    init {
        home.visibility = View.INVISIBLE
        host.addContentView(root, root.layoutParams)
    }

    fun close() {
        home.visibility = View.VISIBLE
        (root.parent as? ViewGroup)?.removeView(root)
    }

    fun pending(label: String) {
        heading.accessibilityLiveRegion = View.ACCESSIBILITY_LIVE_REGION_POLITE
        heading.text = label
    }

    fun returnToParent() = back()

    fun focus() {
        if (list.isInTouchMode) list.requestFocusFromTouch() else list.requestFocus()
    }

    fun display(title: String, rows: List<SettingRow>, position: Int, scale: Float,
                onBack: () -> Unit, viewer: String?, checked: Int? = null, activate: (Int) -> Unit) {
        back = onBack
        heading.text = title
        heading.textSize = 30f * scale
        root.accessibilityPaneTitle = title
        list.clearChoices()
        list.choiceMode = if (checked == null) ListView.CHOICE_MODE_NONE else ListView.CHOICE_MODE_SINGLE
        list.onItemSelectedListener = null
        list.adapter = object : BaseAdapter() {
            override fun getCount() = rows.size
            override fun getItem(position: Int) = rows[position]
            override fun getItemId(position: Int) = position.toLong()
            override fun getView(position: Int, convertView: View?, parent: ViewGroup): View {
                val layout = if (checked == null) R.layout.setting else R.layout.checked_choice
                val view = convertView ?: host.layoutInflater.inflate(layout, parent, false)
                view.setBackgroundResource(R.drawable.setting_row)
                val row = rows[position]
                val label = if (view is TextView) view else view.findViewById<TextView>(android.R.id.text1)
                label.text = row.title
                label.textSize = 18f * scale
                if (checked == null) {
                    view.findViewById<View>(R.id.disclosure).visibility = if (row.opens) View.VISIBLE else View.GONE
                    view.findViewById<TextView>(R.id.setting_value).apply {
                        text = row.value
                        textSize = 17f * scale
                        visibility = if (row.value == null) View.GONE else View.VISIBLE
                    }
                    view.contentDescription = if (row.value == null) row.title
                        else host.getString(R.string.setting_summary, row.title, row.value)
                }
                return view
            }
        }
        val target = position.coerceIn(0, rows.lastIndex)
        art.visibility = if (viewer == null) View.VISIBLE else View.GONE
        art.setImageResource(rows.first().icon)
        root.findViewById<View>(R.id.setting_brand).visibility = if (viewer != null) View.VISIBLE else View.GONE
        root.findViewById<TextView>(R.id.setting_viewer).apply {
            text = viewer
            visibility = if (viewer.isNullOrEmpty()) View.GONE else View.VISIBLE
        }
        list.setOnItemClickListener { _, _, index, _ -> activate(index) }
        if (checked != null) list.setItemChecked(checked, true)
        focus()
        list.setSelection(target)
    }
}
