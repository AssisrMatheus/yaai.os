package os.yaai.tv

import android.content.Context
import android.graphics.Bitmap
import android.graphics.BitmapShader
import android.graphics.Canvas
import android.graphics.LinearGradient
import android.graphics.Matrix
import android.graphics.Paint
import android.graphics.RectF
import android.graphics.Shader
import android.util.AttributeSet
import android.widget.LinearLayout

// screen: docs/screens/tv-home.screen.md#liquid-glass
/** Downsample wide stills on the artwork worker. Retain only the coarsest level. */
internal fun diffuse(source: Bitmap): Bitmap {
    var image = source
    while (image.width > 48) {
        val next = Bitmap.createScaledBitmap(image, image.width / 2, (image.height / 2).coerceAtLeast(1), true)
        if (image !== source) image.recycle()
        image = next
    }
    return image
}

/** A static artwork sample behind the tabs. Focus and clock changes never rebuild the sample. */
internal class NavigationBar(context: Context, attributes: AttributeSet) : LinearLayout(context, attributes) {
    private val density = resources.displayMetrics.density
    private val bounds = RectF()
    private val tint = Paint(Paint.ANTI_ALIAS_FLAG)
    private val rim = Paint(Paint.ANTI_ALIAS_FLAG).apply {
        style = Paint.Style.STROKE
        strokeWidth = density
    }
    private val photo = Paint(Paint.ANTI_ALIAS_FLAG or Paint.FILTER_BITMAP_FLAG)
    private var image: Bitmap? = null
    var glass = true
        set(value) {
            if (field == value) return
            field = value
            if (!value) sample(null)
            invalidate()
        }

    init { setWillNotDraw(false) }

    override fun requestChildFocus(child: android.view.View, focused: android.view.View) {
        super.requestChildFocus(child, focused)
        findViewById<android.widget.TextView>(R.id.nav_name)?.text = child.contentDescription
    }

    override fun clearChildFocus(child: android.view.View) {
        super.clearChildFocus(child)
        findViewById<android.widget.TextView>(R.id.nav_name)?.text = null
    }

    fun sample(bitmap: Bitmap?) {
        if (image === bitmap) return
        image = bitmap
        updateShader()
        invalidate()
    }

    override fun onLayout(changed: Boolean, l: Int, t: Int, r: Int, b: Int) {
        super.onLayout(changed, l, t, r, b)
        val brand = getChildAt(0) as android.widget.TextView
        val fits = brand.width >= brand.paint.measureText(brand.text.toString()) + 16 * density
        brand.visibility = if (fits) VISIBLE else INVISIBLE
        val first = findViewById<android.view.View>(R.id.feed)
        val last = findViewById<android.view.View>(R.id.original)
        bounds.set(minOf(first.left, last.left) - 4 * density, density / 2,
            maxOf(first.right, last.right) + 4 * density, height - density / 2)
    }

    override fun onSizeChanged(w: Int, h: Int, oldWidth: Int, oldHeight: Int) {
        super.onSizeChanged(w, h, oldWidth, oldHeight)
        if (h <= 0) return
        rim.shader = LinearGradient(0f, 0f, 0f, h.toFloat(),
            intArrayOf(0x69FFFFFF, 0x18FFFFFF, 0x0EFFFFFF, 0x33FFFFFF),
            floatArrayOf(0f, 0.24f, 0.76f, 1f), Shader.TileMode.CLAMP)
        updateShader()
    }

    private fun updateShader() {
        val bitmap = image
        photo.shader = if (bitmap == null || width == 0) null else {
            // Match HomeBackdrop's right-aligned, vertically centred artwork in window coordinates.
            val w = resources.displayMetrics.widthPixels.toFloat()
            val h = resources.getDimension(R.dimen.media_height)
            val scale = maxOf(h / bitmap.height, w * 0.76f / bitmap.width)
            BitmapShader(bitmap, Shader.TileMode.CLAMP, Shader.TileMode.CLAMP).apply {
                setLocalMatrix(Matrix().apply {
                    setScale(scale, scale)
                    postTranslate(w - bitmap.width * scale - left, (h - bitmap.height * scale) / 2 - top)
                })
            }
        }
    }

    override fun onDraw(canvas: Canvas) {
        super.onDraw(canvas)
        val radius = bounds.height() / 2
        if (glass && photo.shader != null) canvas.drawRoundRect(bounds, radius, radius, photo)
        tint.color = if (glass) context.getColor(R.color.glass_navigation) else context.getColor(R.color.surface)
        canvas.drawRoundRect(bounds, radius, radius, tint)
        if (glass) canvas.drawRoundRect(bounds, radius, radius, rim)
    }
}
