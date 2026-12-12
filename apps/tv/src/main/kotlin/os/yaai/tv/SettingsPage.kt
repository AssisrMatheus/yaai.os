package os.yaai.tv

import android.app.Activity
import android.view.View
import android.view.ViewGroup
import android.widget.BaseAdapter
import android.widget.ImageView
import android.widget.ListView
import android.widget.TextView

// screen: docs/screens/tv-settings.screen.md
internal data class SettingRow(val title: String, val value: String? = null, val icon: Int = R.drawable.player_equalizer)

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
                onBack: () -> Unit, checked: Int? = null, activate: (Int) -> Unit) {
        back = onBack
        heading.text = title
        heading.textSize = 34f * scale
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
        fun preview(index: Int) = art.setImageResource(rows[index].icon)
        preview(target)
        list.onItemSelectedListener = object : android.widget.AdapterView.OnItemSelectedListener {
            override fun onItemSelected(parent: android.widget.AdapterView<*>, view: View?, position: Int, id: Long) =
                preview(position)
            override fun onNothingSelected(parent: android.widget.AdapterView<*>) = Unit
        }
        list.setOnItemClickListener { _, _, index, _ -> activate(index) }
        if (checked != null) list.setItemChecked(checked, true)
        focus()
        list.setSelection(target)
    }
}
