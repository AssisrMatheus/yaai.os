package os.yaai.tv

import android.app.Activity
import android.app.Dialog
import android.graphics.drawable.GradientDrawable
import android.widget.LinearLayout
import android.widget.TextView

// screen: docs/screens/tv-home.screen.md#library
internal fun Activity.profilePage(names: List<String>, current: Int, scale: Float, select: (Int) -> Unit): Dialog {
    val page = Dialog(this, R.style.vision)
    page.setContentView(R.layout.profiles)
    val row = page.findViewById<LinearLayout>(R.id.profile_row)
    VisionAccent(this).tintCanvas(page.findViewById(R.id.profile_canvas))
    val palette = resources.getIntArray(R.array.profile_colors)
    page.findViewById<TextView>(R.id.profile_heading).textSize = 34 * scale
    val density = resources.displayMetrics.density
    names.forEachIndexed { index, name ->
        val target = layoutInflater.inflate(R.layout.profile_target, row, false)
        val size = 132 * density * scale
        target.layoutParams.width = (size + 20 * density).toInt()
        target.layoutParams.height = ((132 + 62) * scale * density + 20 * density).toInt()
        target.background = android.graphics.drawable.InsetDrawable(getDrawable(R.drawable.portrait_focus), 0, 0, 0,
            target.layoutParams.height - target.layoutParams.width)
        val inset = (10 * density).toInt()
        target.setPadding(inset, inset, inset, inset)
        val add = index == names.lastIndex
        val initial = target.findViewById<TextView>(R.id.profile_initial)
        initial.layoutParams.height = size.toInt()
        initial.textSize = 62 * scale
        val face = if (add) getColor(R.color.surface) else palette[Math.floorMod(name.hashCode(), palette.size)]
        initial.background = GradientDrawable(GradientDrawable.Orientation.TL_BR,
            intArrayOf(face, getColor(R.color.slate))).apply { cornerRadius = resources.getDimension(R.dimen.radius_control) }
        if (add) {
            val icon = getDrawable(R.drawable.vision_icon_user)!!
            val side = (size * 0.44f).toInt()
            icon.setBounds(0, 0, side, side)
            initial.setCompoundDrawables(null, icon, null, null)
            initial.gravity = android.view.Gravity.TOP or android.view.Gravity.CENTER_HORIZONTAL
            initial.setPadding(0, (initial.layoutParams.height - side) / 2, 0, 0)
        } else {
            val end = android.icu.text.BreakIterator.getCharacterInstance().apply { setText(name) }.next()
            initial.text = if (end > 0) name.substring(0, end) else ""
        }
        target.findViewById<TextView>(R.id.profile_name).apply {
            text = name
            textSize = 18 * scale
            if (index == current) setCompoundDrawablesRelativeWithIntrinsicBounds(R.drawable.vision_icon_check, 0, 0, 0)
            compoundDrawableTintList = getColorStateList(R.color.foreground)
        }
        target.contentDescription = name
        target.setOnFocusChangeListener { view, focused -> view.isSelected = focused }
        target.setOnClickListener {
            page.dismiss()
            select(index)
        }
        row.addView(target)
    }
    page.show()
    row.getChildAt(current.coerceIn(0, names.lastIndex)).requestFocusFromTouch()
    return page
}
