package os.yaai.tv

import android.content.res.Resources
import android.graphics.Bitmap
import android.graphics.BitmapShader
import android.graphics.Canvas
import android.graphics.Matrix
import android.graphics.Paint
import android.graphics.Rect
import android.graphics.RectF
import android.graphics.Shader
import android.graphics.drawable.BitmapDrawable

// screen: docs/screens/tv-home.screen.md#featured-artwork
internal class TileArt(resources: Resources, image: Bitmap, val diffusion: Bitmap? = null, private var progress: Float = 0f, duration: String? = null, live: Boolean = false, youtube: Boolean = false) : BitmapDrawable(resources, image) {
    private val time = duration?.takeIf { it.isNotBlank() }?.let { TimeLabel(resources, it, live) }
    var magnification = 1f
        set(value) {
            if (value == field) return
            field = value
            if (time != null) invalidateSelf()
        }
    private val radius = resources.getDimension(R.dimen.radius_art)
    private val channel = youtube
    private var played = resources.getColor(if (youtube) R.color.video_history else R.color.played, null)
    private val shadow = resources.getColor(if (youtube) R.color.video_remaining else R.color.track_shadow, null)
    private val frame = RectF()
    private val pixels = BitmapShader(image, Shader.TileMode.CLAMP, Shader.TileMode.CLAMP)
    private val brush = Paint(Paint.ANTI_ALIAS_FLAG or Paint.FILTER_BITMAP_FLAG).apply { shader = pixels }

    private val rail = if (channel || progress > 0f) Paint(Paint.ANTI_ALIAS_FLAG).apply {
        strokeCap = Paint.Cap.ROUND
        strokeWidth = radius * 0.48f
    } else null

    fun watched(percent: Int) {
        if (!channel) return
        progress = percent.coerceIn(0, 100) / 100f
        invalidateSelf()
    }

    fun accent(color: Int) {
        if (!channel && rail != null && played != color) {
            played = color
            invalidateSelf()
        }
    }

    override fun onBoundsChange(bounds: Rect) {
        super.onBoundsChange(bounds)
        val source = RectF(0f, 0f, bitmap.width.toFloat(), bitmap.height.toFloat())
        val transform = Matrix()
        transform.setRectToRect(source, RectF(bounds), Matrix.ScaleToFit.CENTER)
        transform.mapRect(frame, source)
        pixels.setLocalMatrix(transform)
    }

    override fun draw(canvas: Canvas) {
        canvas.drawRoundRect(frame, radius, radius, brush)
        time?.draw(canvas, frame, magnification, progress > 0f)
        if (progress <= 0f) return
        val line = rail ?: return
        val left = frame.left + radius
        val right = frame.right - radius
        val y = frame.bottom - radius * 0.76f
        if (left >= right || y <= frame.top) return
        line.color = shadow
        canvas.drawLine(left, y, right, y, line)
        line.color = played
        canvas.drawLine(left, y, left + (right - left) * progress, y, line)
    }
}

// screen: docs/screens/tv-home.screen.md#featured-artwork
/** Keep up to two rows on either side for vertical navigation. */
internal fun nearbyRows(count: Int, selected: Int, columns: Int): IntRange {
    if (count <= 0) return 0 until 0
    val row = selected.coerceIn(0, count - 1) / columns
    return maxOf(0, row - 2) * columns until minOf(count, (row + 3) * columns)
}

// spec: docs/architecture/vision.md#thumbnail-time
private class TimeLabel(resources: Resources, private val value: String, live: Boolean) {
    private val unit = resources.displayMetrics.density
    private val plate = Paint(Paint.ANTI_ALIAS_FLAG).apply { color = resources.getColor(if (live) R.color.live_plate else R.color.duration_ink, null) }
    private val digits = Paint(Paint.ANTI_ALIAS_FLAG).apply {
        color = resources.getColor(R.color.foreground, null)
        textSize = resources.getDimension(R.dimen.duration_size)
        typeface = resources.getFont(R.font.allo)
        fontFeatureSettings = "tnum"
    }
    private val width = digits.measureText(value) + 10 * unit
    private val height = digits.descent() - digits.ascent() + 3 * unit
    private val baseline = -digits.descent() - 1.5f * unit

    fun draw(canvas: Canvas, rect: RectF, factor: Float, raised: Boolean) {
        if (width > rect.width() * factor || height > rect.height() * factor) return
        canvas.save()
        canvas.translate(rect.right - 5 * unit, rect.bottom - (if (raised) 10 else 5) * unit)
        canvas.scale(1 / factor, 1 / factor)
        canvas.drawRoundRect(-width, -height, 0f, 0f, 4 * unit, 4 * unit, plate)
        canvas.drawText(value, -width + 5 * unit, baseline, digits)
        canvas.restore()
    }
}

// Only remove a known 4:3 container's black padding. Preserve artwork on either edge.
internal fun videoBitmap(bytes: ByteArray, limit: Int): Bitmap? {
    val image = cardBitmap(bytes, limit) ?: return null
    val width = image.width
    val height = image.height
    if (width * 3 != height * 4 || width < 96) return image
    val bar = height / 8
    val pixels = IntArray(width * bar)
    for (top in intArrayOf(0, height - bar)) {
        image.getPixels(pixels, 0, width, 0, top, width, bar)
        if (!blackPadding(pixels)) return image
    }
    return Bitmap.createBitmap(image, 0, bar, width, height - bar * 2)
}

internal fun blackPadding(pixels: IntArray) = pixels.all {
    (it ushr 16 and 255) <= 24 && (it ushr 8 and 255) <= 24 && (it and 255) <= 24
}
