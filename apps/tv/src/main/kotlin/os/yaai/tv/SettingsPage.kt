package os.yaai.tv

import android.app.Activity
import android.view.View
import android.view.ViewGroup
import android.widget.BaseAdapter
import android.widget.ImageView
import android.widget.ListView
import android.widget.TextView

// screen: docs/screens/tv-settings.screen.md
internal data class SettingRow(val title: String, val value: String? = null, val icon: Int = R.drawable.player_equalizer, val opens: Boolean = false, val swatch: Int? = null)

// A single full-screen destination. Child lists replace the reading column in place.
internal class SettingsPage(private val host: Activity) {
    private val root = host.layoutInflater.inflate(R.layout.settings_page, host.findViewById(android.R.id.content), false)
    private val heading = root.findViewById<TextView>(R.id.setting_heading)
    private val art = root.findViewById<ImageView>(R.id.setting_art)
    private val list = root.findViewById<ListView>(R.id.setting_rows)
    private val home = host.findViewById<ViewGroup>(R.id.home_root)
    private val previousFocusPolicy = home.descendantFocusability
    // spec: docs/screens/tv-settings.screen.md#subtitles
    private var sample: SubtitleSample? = null
    private fun captionSample(): SubtitleSample = sample ?: SubtitleSample(host).also { view ->
        val column = art.parent as ViewGroup
        column.addView(view, column.indexOfChild(art), android.widget.LinearLayout.LayoutParams(-1, -2))
        sample = view
    }
    var primary = R.color.sea_glass
    private var back: () -> Unit = {}

    init {
        root.findViewById<OrbitBackdrop>(R.id.settings_backdrop).requestedMotion =
            host.findViewById<OrbitBackdrop>(R.id.orbit_backdrop).requestedMotion
        home.descendantFocusability = ViewGroup.FOCUS_BLOCK_DESCENDANTS
        home.visibility = View.INVISIBLE
        host.addContentView(root, root.layoutParams)
    }

    fun close() {
        home.descendantFocusability = previousFocusPolicy
        home.visibility = View.VISIBLE
        (root.parent as? ViewGroup)?.removeView(root)
    }

    fun pending(label: String) {
        heading.accessibilityLiveRegion = View.ACCESSIBILITY_LIVE_REGION_POLITE
        heading.text = label
    }

    fun returnToParent() = back()

    fun checkChoice(position: Int) = list.setItemChecked(position, true)

    fun focus() {
        if (list.isInTouchMode) list.requestFocusFromTouch() else list.requestFocus()
    }

    fun display(title: String, rows: List<SettingRow>, position: Int, scale: Float,
                onBack: () -> Unit, viewer: String?, checked: Int? = null,
                caption: ((Int) -> SubtitleLook)? = null, face: Int? = null, activate: (Int) -> Unit) {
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
                view.pointerIcon = android.view.PointerIcon.getSystemIcon(host, android.view.PointerIcon.TYPE_HAND)
                val label = if (view is TextView) view else view.findViewById<TextView>(android.R.id.text1)
                label.text = row.title
                row.swatch?.let { color ->
                    val dot = android.graphics.drawable.GradientDrawable().apply {
                        shape = android.graphics.drawable.GradientDrawable.OVAL
                        setColor(host.getColor(color))
                        val size = (20 * host.resources.displayMetrics.density * scale).toInt()
                        setSize(size, size)
                        setStroke((host.resources.displayMetrics.density).toInt(), host.getColor(R.color.on_selected))
                    }
                    label.compoundDrawablePadding = (12 * host.resources.displayMetrics.density).toInt()
                    label.setCompoundDrawablesRelativeWithIntrinsicBounds(dot, null, null, null)
                }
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
        art.visibility = if (face != null || viewer == null && caption == null) View.VISIBLE else View.GONE
        if (caption != null) captionSample().visibility = View.VISIBLE else sample?.visibility = View.GONE
        art.setImageResource(rows.first().icon)
        fun preview(position: Int) {
            val color = rows.getOrNull(position)?.swatch ?: primary
            if (face == null) art.imageTintList = host.getColorStateList(color)
            else {
                art.imageTintList = null
                art.setImageDrawable(host.avatar(face, color, art.layoutParams.width))
            }
            VisionAccent(host, host.getColor(color)).tintCanvas(root)
            caption?.let { captionSample().show(it(position.coerceIn(0, rows.lastIndex))) }
        }
        preview(target)
        if (rows.first().swatch != null || caption != null) {
            list.onItemSelectedListener = object : android.widget.AdapterView.OnItemSelectedListener {
                override fun onItemSelected(parent: android.widget.AdapterView<*>, view: View?, position: Int, id: Long) = preview(position)
                override fun onNothingSelected(parent: android.widget.AdapterView<*>) = preview(target)
            }
        }
        root.findViewById<View>(R.id.setting_brand).visibility = if (viewer != null && face == null) View.VISIBLE else View.GONE
        root.findViewById<TextView>(R.id.setting_viewer).apply {
            setTextColor(host.getColor(primary))
            text = viewer
            visibility = if (viewer.isNullOrEmpty()) View.GONE else View.VISIBLE
        }
        list.setOnItemClickListener { _, _, index, _ -> activate(index) }
        if (checked != null) checkChoice(checked)
        focus()
        list.setSelection(target)
    }
}
