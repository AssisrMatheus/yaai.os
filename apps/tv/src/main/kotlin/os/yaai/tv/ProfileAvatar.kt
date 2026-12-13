package os.yaai.tv

import android.app.AlertDialog
import android.content.Context
import android.graphics.Bitmap
import android.graphics.Canvas
import android.graphics.Color
import android.graphics.LinearGradient
import android.graphics.Paint
import android.graphics.Shader
import android.graphics.drawable.BitmapDrawable
import android.widget.GridLayout
import android.widget.ImageButton

// spec: docs/specs/profile-store.spec.md#preferences
// Persisted positions. Keep these single glyphs available on Android 30.
private val faces = listOf(
    "🦊", "🦉", "🤖", "🪐", "🎬", "🎧",
    "🐱", "🐻", "🐺", "🐼", "🐧", "🐰",
    "👽", "👻", "🚀", "🌙", "🌞", "⭐",
    "🌵", "🍄", "🍃", "☕", "🍿", "👑"
)

// spec: docs/architecture/vision.md#viewer-color
// Rasterize at the target size so emoji fallback and alignment match in every host.
internal fun Context.avatar(index: Int, accent: Int, side: Int, checked: Boolean = false): BitmapDrawable {
    val bitmap = Bitmap.createBitmap(side, side, Bitmap.Config.ARGB_8888)
    val canvas = Canvas(bitmap)
    val center = side / 2f
    val hsv = FloatArray(3)
    Color.colorToHSV(getColor(accent), hsv)
    val saturation = hsv[1]
    val brightness = hsv[2]
    fun shade(depth: Float, extra: Float): Int {
        hsv[1] = (saturation + extra).coerceAtMost(1f)
        hsv[2] = brightness * depth
        return Color.HSVToColor(hsv)
    }
    val paint = Paint(Paint.ANTI_ALIAS_FLAG)
    paint.shader = LinearGradient(0f, 0f, 0f, side.toFloat(),
        intArrayOf(getColor(accent), shade(.86f, .18f), shade(.58f, .28f)), null, Shader.TileMode.CLAMP)
    canvas.drawCircle(center, center, center, paint)
    paint.shader = null
    paint.style = Paint.Style.STROKE
    paint.strokeWidth = side * .025f
    paint.color = getColor(R.color.glass_rim)
    canvas.drawCircle(center, center, center - paint.strokeWidth / 2, paint)
    paint.style = Paint.Style.FILL
    paint.color = getColor(R.color.foreground)
    paint.textSize = side * .54f
    paint.textAlign = Paint.Align.CENTER
    canvas.drawText(faces.getOrElse(index) { faces.first() }, center, center - (paint.ascent() + paint.descent()) / 2, paint)
    if (checked) {
        canvas.drawCircle(side * .84f, side * .84f, side * .16f, paint)
        getDrawable(R.drawable.vision_icon_check)!!.mutate().apply {
            setTint(getColor(R.color.on_selected))
            val start = (side * .72f).toInt()
            val end = (side * .96f).toInt()
            setBounds(start, start, end, end)
            draw(canvas)
        }
    }
    return BitmapDrawable(resources, bitmap)
}

// screen: docs/screens/tv-settings.screen.md#edit-profile
internal fun Context.avatarPicker(current: Int, accent: Int, scale: Float, choose: (Int) -> Unit): AlertDialog {
    val grid = GridLayout(this).apply { columnCount = 6 }
    val density = resources.displayMetrics.density
    val size = (78 * density * scale).toInt()
    val inset = (8 * density).toInt()
    val panel = android.widget.FrameLayout(this).apply {
        setPadding(0, inset, 0, inset)
        addView(grid, android.widget.FrameLayout.LayoutParams(
            android.view.ViewGroup.LayoutParams.WRAP_CONTENT, android.view.ViewGroup.LayoutParams.WRAP_CONTENT,
            android.view.Gravity.CENTER))
    }
    val dialog = AlertDialog.Builder(this).setTitle(R.string.avatar).setView(panel).create()
    faces.forEachIndexed { index, emoji ->
        grid.addView(ImageButton(this).apply {
            contentDescription = emoji
            isFocusable = true
            setDefaultFocusHighlightEnabled(false)
            setBackgroundResource(R.drawable.avatar_focus)
            setPadding(inset, inset, inset, inset)
            setImageDrawable(avatar(index, accent, size - 2 * inset, current == index))
            isSelected = current == index
            setOnClickListener {
                dialog.dismiss()
                choose(index)
            }
        }, size, size)
    }
    dialog.show()
    grid.getChildAt(current.coerceIn(faces.indices)).requestFocusFromTouch()
    return dialog
}
