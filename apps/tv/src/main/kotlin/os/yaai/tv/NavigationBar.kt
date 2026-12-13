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
import android.view.MotionEvent
import android.view.View
import android.widget.LinearLayout
import android.widget.TextView

// screen: docs/screens/tv-home.screen.md#liquid-glass
/** Downsample wide stills on the artwork worker. Retain only the coarsest level. */
internal fun diffuse(source: Bitmap, maximumWidth: Int = 48): Bitmap {
    require(maximumWidth > 0)
    var image = source
    while (image.width > maximumWidth) {
        val next = Bitmap.createScaledBitmap(image, image.width / 2, (image.height / 2).coerceAtLeast(1), true)
        if (image !== source) image.recycle()
        image = next
    }
    return image
}

// spec: docs/architecture/vision.md#retained-navigation-lens
/** A static artwork sample behind the tabs. Focus and clock changes never rebuild the sample. */
internal class NavigationBar(context: Context, attributes: AttributeSet) : LinearLayout(context, attributes) {
    private val density = resources.displayMetrics.density
    private val bounds = RectF()
    private var navigation = VisionAccent(context).navigation

    fun accent(palette: VisionAccent) {
        navigation = palette.navigation
        invalidate()
    }

    private val tint = Paint(Paint.ANTI_ALIAS_FLAG)
    private val rim = Paint(Paint.ANTI_ALIAS_FLAG).apply {
        style = Paint.Style.STROKE
        strokeWidth = density
    }
    private val photo = Paint(Paint.ANTI_ALIAS_FLAG or Paint.FILTER_BITMAP_FLAG)
    private val bevel = Paint(Paint.ANTI_ALIAS_FLAG or Paint.FILTER_BITMAP_FLAG).apply {
        style = Paint.Style.STROKE
        strokeWidth = resources.getDimension(R.dimen.lens_bevel)
        alpha = resources.getInteger(R.integer.lens_strength)
    }
    private val inset = RectF()
    private val transform = Matrix()
    private val bendX = resources.getDimension(R.dimen.lens_bend_x)
    private val bendY = resources.getDimension(R.dimen.lens_bend_y)
    private var shift = 0f
    private var image: Bitmap? = null
    var glass = true
        set(value) {
            if (field == value) return
            field = value
            if (!value) sample(null)
            invalidate()
        }

    init { setWillNotDraw(false) }

    private var anchor: View? = null
    private val tip get() = rootView.findViewById<TextView>(R.id.nav_tip)
    private val clear = Runnable { dismissTip() }
    private val describe = Runnable {
        val button = anchor ?: return@Runnable
        if (!button.isShown || !button.hasWindowFocus() || !(button.hasFocus() || button.isHovered)) return@Runnable
        val label = tip
        label.text = button.contentDescription
        label.measure(MeasureSpec.UNSPECIFIED, MeasureSpec.UNSPECIFIED)
        val center = x + button.x + button.width / 2f
        label.x = (center - label.measuredWidth / 2f).coerceIn(x, x + (width - label.measuredWidth).coerceAtLeast(0))
        label.y = y + height + 6 * density
        label.visibility = VISIBLE
        postDelayed(clear, 2000)
    }

    fun dismissTip() {
        removeCallbacks(describe)
        removeCallbacks(clear)
        anchor = null
        tip?.visibility = INVISIBLE
    }

    private fun hint(button: View, show: Boolean) {
        if (!show && anchor !== button) return
        dismissTip()
        if (show) {
            anchor = button
            postDelayed(describe, 700)
        }
    }

    override fun onWindowFocusChanged(hasWindowFocus: Boolean) {
        super.onWindowFocusChanged(hasWindowFocus)
        if (!hasWindowFocus) dismissTip()
    }

    override fun onFinishInflate() {
        super.onFinishInflate()
        for (id in listOf(R.id.find, R.id.queue, R.id.settings, R.id.tv_update)) {
            val icon = findViewById<View>(id)
            icon.setOnFocusChangeListener { view, focused ->
                if (id == R.id.tv_update) view.isSelected = focused
                hint(view, focused)
            }
            icon.setOnHoverListener { button, event ->
                when (event.actionMasked) {
                    MotionEvent.ACTION_HOVER_ENTER -> hint(button, true)
                    MotionEvent.ACTION_HOVER_EXIT -> hint(button, false)
                }
                false
            }
        }
    }

    fun sample(bitmap: Bitmap?, refract: Boolean = true, offset: Float = 0f) {
        val next = if (glass) bitmap else null
        val lens = next != null && refract
        if (image !== next || (bevel.shader != null) != lens) {
            image = next
            photo.shader = next?.let { BitmapShader(it, Shader.TileMode.CLAMP, Shader.TileMode.CLAMP) }
            bevel.shader = if (refract && next != null) BitmapShader(next, Shader.TileMode.CLAMP, Shader.TileMode.CLAMP) else null
        } else if (shift == offset) return
        shift = offset
        alignSample()
        invalidate()
    }

    override fun onLayout(changed: Boolean, l: Int, t: Int, r: Int, b: Int) {
        super.onLayout(changed, l, t, r, b)
        val first = findViewById<android.view.View>(R.id.find)
        val last = findViewById<View>(R.id.tv_update).takeIf { it.visibility == VISIBLE } ?: findViewById<View>(R.id.settings)
        val start = minOf(first.left, last.left) - 4 * density
        val end = maxOf(first.right, last.right) + 4 * density
        if (!changed && start == bounds.left && end == bounds.right) return
        bounds.set(start, density / 2, end, height - density / 2)
        inset.set(bounds)
        inset.inset(bevel.strokeWidth / 2, bevel.strokeWidth / 2)
        alignSample()
        invalidate()
    }

    override fun onSizeChanged(w: Int, h: Int, oldWidth: Int, oldHeight: Int) {
        super.onSizeChanged(w, h, oldWidth, oldHeight)
        if (h <= 0) return
        rim.shader = LinearGradient(0f, 0f, 0f, h.toFloat(),
            intArrayOf(0x69FFFFFF, 0x18FFFFFF, 0x0EFFFFFF, 0x33FFFFFF),
            floatArrayOf(0f, 0.24f, 0.76f, 1f), Shader.TileMode.CLAMP)
    }

    private fun alignSample() {
        val bitmap = image ?: return
        if (bounds.isEmpty) return
        // HomeBackdrop's still is right-aligned and vertically centred under the content padding.
        val w = rootView.width.toFloat()
        val h = resources.getDimensionPixelSize(R.dimen.media_height)
        val scale = maxOf(h.toFloat() / bitmap.height, w * 0.76f / bitmap.width)
        transform.setScale(scale, scale)
        transform.postTranslate(w - bitmap.width * scale - left + shift, (h - bitmap.height * scale) / 2 - top)
        photo.shader?.setLocalMatrix(transform)
        val edge = bevel.shader ?: return
        // Inverse lookup compresses the rim toward the centre, bounded even for narrow bars.
        transform.postScale(1 + 2 * bendX / bounds.width(), 1 + 2 * bendY / bounds.height(),
            bounds.centerX(), bounds.centerY())
        edge.setLocalMatrix(transform)
    }

    override fun onDraw(canvas: Canvas) {
        super.onDraw(canvas)
        val radius = bounds.height() / 2
        if (glass && photo.shader != null) canvas.drawRoundRect(bounds, radius, radius, photo)
        tint.color = if (glass) navigation else context.getColor(R.color.surface)
        canvas.drawRoundRect(bounds, radius, radius, tint)
        if (glass && bevel.shader != null) {
            val innerRadius = inset.height() / 2
            canvas.drawRoundRect(inset, innerRadius, innerRadius, bevel)
        }
        if (glass) canvas.drawRoundRect(bounds, radius, radius, rim)
    }
}
