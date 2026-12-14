package os.yaai.tv

import android.content.Context
import android.graphics.Bitmap
import android.graphics.Canvas
import android.graphics.LinearGradient
import android.graphics.Paint
import android.graphics.RadialGradient
import android.graphics.RectF
import android.graphics.Shader
import android.util.AttributeSet
import android.view.View

// screen: docs/screens/tv-home.screen.md#featured-artwork
internal class HomeBackdrop(context: Context, attributes: AttributeSet) : View(context, attributes) {
    private val artEase = android.view.animation.PathInterpolator(0.215f, 0.61f, 0.355f, 1f)
    private val ink = context.getColor(R.color.background)
    private val transparent = ink and 0xFFFFFF
    private val photo = Paint(Paint.FILTER_BITMAP_FLAG)
    private val vertical = Paint()
    private val horizontal = Paint()
    private val ambient = Paint()
    private val frame = RectF()
    private var image: Bitmap? = null
    private var full = false
    val currentStill: Bitmap? get() = if (full) image else null
    val hasArtwork get() = image != null || underlay != null
    var artworkChanged: () -> Unit = {}
    private var underlay: Bitmap? = null
    private val enlarged = RectF()
    private val soft = Paint(Paint.FILTER_BITMAP_FLAG)
    private var transition: android.animation.ValueAnimator? = null

    fun placeholder(sample: Bitmap?) {
        transition?.cancel()
        animate().cancel()
        alpha = 1f
        image = null
        full = false
        underlay = sample
        artworkChanged()
        invalidate()
    }

    fun resolve(still: Bitmap, motion: Boolean) {
        if (image === still) return
        transition?.cancel()
        animate().cancel()
        alpha = 1f
        image = still
        artworkChanged()
        full = true
        frameArtwork()
        if (!motion || underlay == null) {
            underlay = null
            photo.alpha = 255
            invalidate()
            return
        }
        photo.alpha = 0
        transition = android.animation.ValueAnimator.ofInt(0, 255).apply {
            duration = 220
            interpolator = artEase
            addUpdateListener {
                photo.alpha = it.animatedValue as Int
                if (photo.alpha == 255) underlay = null
                invalidate()
            }
            start()
        }
    }

    override fun onDetachedFromWindow() {
        transition?.cancel()
        super.onDetachedFromWindow()
    }
    private var accent = VisionAccent(context)

    fun accent(value: VisionAccent) {
        accent = value
        frameArtwork()
        invalidate()
    }

    fun show(next: Bitmap?, wide: Boolean, motion: Boolean) {
        if (image === next && full == wide && underlay == null) return
        transition?.cancel()
        underlay = null
        photo.alpha = 255
        animate().cancel()
        image = next
        artworkChanged()
        full = wide
        frameArtwork()
        alpha = if (motion && next != null) 0.34f else 1f
        if (alpha < 1f) animate().alpha(1f).setInterpolator(artEase).setDuration(resources.getInteger(R.integer.art_arrival).toLong()).start()
        invalidate()
    }

    private var leading = 0

    // screen: docs/screens/tv-home.screen.md#library
    fun reserve(pixels: Int) {
        if (pixels == leading) return
        leading = pixels
        if (width > 0) shade(width)
        invalidate()
    }

    private fun shade(w: Int) {
        horizontal.shader = LinearGradient(leading.toFloat(), 0f, w.toFloat(), 0f,
            intArrayOf(ink, ink, transparent or 0xC0000000.toInt(), transparent),
            floatArrayOf(0f, 0.26f, 0.53f, 0.76f), Shader.TileMode.CLAMP)
    }

    override fun onSizeChanged(w: Int, h: Int, oldWidth: Int, oldHeight: Int) {
        if (w <= 0 || h <= 0) return
        enlarged.set(0f, 0f, w.toFloat(), h.toFloat())
        vertical.shader = LinearGradient(0f, 0f, 0f, h.toFloat(),
            intArrayOf(ink, transparent or 0xAC000000.toInt(), transparent, transparent, ink),
            floatArrayOf(0f, 0.2f, 0.4f, 0.65f, 1f), Shader.TileMode.CLAMP)
        shade(w)
        frameArtwork()
    }

    private fun frameArtwork() {
        val bitmap = image ?: return
        if (width == 0 || height == 0) return
        if (full) {
            val scale = maxOf(height.toFloat() / bitmap.height, width * 0.76f / bitmap.width)
            val top = (height - scale * bitmap.height) / 2f
            frame.set(width - scale * bitmap.width, top, width.toFloat(), height - top)
        } else {
            // Only software-decoded artwork reaches this view. Sample inside the cover edges.
            val highlight = accent.atmosphere(bitmap.getPixel(bitmap.width / 3, bitmap.height / 3))
            ambient.shader = RadialGradient(width * 0.75f, height * 0.47f, width * 0.6f,
                (highlight and 0xFFFFFF) or 0x75000000, transparent, Shader.TileMode.CLAMP)
        }
    }

    override fun onDraw(canvas: Canvas) {
        if (image == null && underlay == null) return
        underlay?.let { canvas.drawBitmap(it, null, enlarged, soft) }
        image?.let { if (full) canvas.drawBitmap(it, null, frame, photo) else canvas.drawPaint(ambient) }
        canvas.drawPaint(horizontal)
        canvas.drawPaint(vertical)
    }
}

// Preserve TextView's measurement and accessibility semantics while the artwork loads.
// screen: docs/screens/tv-home.screen.md#featured-artwork
internal class TitleHeadline(context: Context, attributes: AttributeSet) : android.widget.TextView(context, attributes) {
    private val ink = Paint(Paint.FILTER_BITMAP_FLAG)
    private val target = RectF()
    var logo: Bitmap? = null
        set(value) {
            if (field === value) return
            field = value
            invalidate()
        }

    override fun onDraw(canvas: Canvas) {
        val image = logo ?: return super.onDraw(canvas)
        val zoom = minOf(1f, width.toFloat() / image.width, height.toFloat() / image.height)
        val w = image.width * zoom
        val h = image.height * zoom
        if (w < 2.5f * textSize || h < 0.85f * textSize) return super.onDraw(canvas)
        val start = if (layoutDirection == LAYOUT_DIRECTION_RTL) width - w else 0f
        val top = (height - h) / 2f
        target.set(start, top, start + w, top + h)
        canvas.drawBitmap(image, null, target, ink)
    }
}

// Reject plates, empty images and titles that would disappear against a dark backdrop.
// screen: docs/screens/tv-home.screen.md#featured-artwork
internal fun readableLogo(pixels: IntArray): Boolean {
    var clear = 0
    var solid = 0
    var light = 0
    for (pixel in pixels) {
        val alpha = pixel ushr 24
        if (alpha < 32) clear++
        if (alpha < 192) continue
        solid++
        val r = pixel ushr 16 and 255
        val g = pixel ushr 8 and 255
        val b = pixel and 255
        if (r * 21 + g * 72 + b * 7 >= 15000) light++
    }
    return pixels.isNotEmpty() && clear * 10 >= pixels.size && solid * 20 >= pixels.size && light * 3 >= solid * 2
}
