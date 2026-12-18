package os.yaai.tv

import android.app.Activity
import android.app.Dialog
import android.graphics.drawable.GradientDrawable
import android.widget.LinearLayout
import android.widget.TextView

// screen: docs/screens/tv-home.screen.md#library
// spec: docs/specs/tv-prefetch.spec.md#intents
internal fun Activity.profilePage(rows: org.json.JSONArray, current: Int, scale: Float, motion: () -> Boolean?,
                                  intent: (Int) -> Unit = {}, select: (Int) -> Unit): Dialog {
    val page = Dialog(this, R.style.vision)
    page.setContentView(R.layout.profiles)
    val backdrop = page.findViewById<OrbitBackdrop>(R.id.profile_backdrop)
    backdrop.requestedMotion = motion
    val active = viewerPrimary()
    var focused = active
    var hovered: Int? = null
    val row = page.findViewById<LinearLayout>(R.id.profile_row)
    VisionAccent(this).tintCanvas(page.findViewById(R.id.profile_canvas))
    val names = List(rows.length()) { rows.getJSONObject(it).getString("name") } + getString(R.string.add_profile)
    page.findViewById<TextView>(R.id.profile_heading).textSize = 34 * scale
    val density = resources.displayMetrics.density
    names.forEachIndexed { index, name ->
        val target = layoutInflater.inflate(R.layout.profile_target, row, false)
        val size = 132 * density * scale
        target.layoutParams.width = (size + 20 * density).toInt()
        target.layoutParams.height = ((132 + 62) * scale * density + 20 * density).toInt()
        target.background = android.graphics.drawable.InsetDrawable(getDrawable(R.drawable.avatar_focus), 0, 0, 0,
            target.layoutParams.height - target.layoutParams.width)
        val inset = (10 * density).toInt()
        target.setPadding(inset, inset, inset, inset)
        val add = index == names.lastIndex
        val portrait = target.findViewById<TextView>(R.id.profile_avatar)
        portrait.layoutParams.height = size.toInt()
        if (add) {
            portrait.background = GradientDrawable().apply {
                shape = GradientDrawable.OVAL
                setColor(getColor(R.color.surface))
            }
            val icon = getDrawable(R.drawable.vision_icon_user)!!
            val side = (size * 0.44f).toInt()
            icon.setBounds(0, 0, side, side)
            portrait.setCompoundDrawables(null, icon, null, null)
            portrait.gravity = android.view.Gravity.TOP or android.view.Gravity.CENTER_HORIZONTAL
            portrait.setPadding(0, (portrait.layoutParams.height - side) / 2, 0, 0)
        } else {
            val profile = rows.getJSONObject(index)
            portrait.background = avatar(profile.optInt("avatar", 0), ViewerColor.from(profile).color, size.toInt(), index == current)
        }
        target.findViewById<TextView>(R.id.profile_name).apply {
            text = name
            textSize = 18 * scale
        }
        val color = if (add) active else getColor(ViewerColor.from(rows.getJSONObject(index)).color)
        target.setOnFocusChangeListener { _, hasFocus ->
            if (hasFocus) {
                focused = color
                backdrop.primary = color
                if (!add) intent(index)
            }
        }
        target.setOnHoverListener { _, event ->
            when (event.actionMasked) {
                android.view.MotionEvent.ACTION_HOVER_ENTER -> {
                    hovered = index
                    backdrop.primary = color
                    if (!add) intent(index)
                }
                android.view.MotionEvent.ACTION_HOVER_EXIT -> if (hovered == index) {
                    hovered = null
                    backdrop.primary = focused
                }
            }
            false
        }
        target.contentDescription = name
        target.isSelected = index == current
        target.setOnClickListener {
            page.dismiss()
            select(index)
        }
        row.addView(target)
    }
    page.show()
    val start = current.coerceIn(0, names.lastIndex)
    row.getChildAt(start).requestFocusFromTouch()
    // The profile that opens focused is an intent from the first frame, whether or not focus is reported for it.
    if (start < rows.length()) intent(start)
    return page
}
