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
    private val ink = context.getColor(R.color.background)
    private val transparent = ink and 0xFFFFFF
    private val photo = Paint(Paint.FILTER_BITMAP_FLAG)
    private val vertical = Paint()
    private val horizontal = Paint()
    private val ambient = Paint()
    private val frame = RectF()
    private var image: Bitmap? = null
    private var full = false

    fun show(next: Bitmap?, wide: Boolean, motion: Boolean) {
        if (image === next && full == wide) return
        animate().cancel()
        image = next
        full = wide
        frameArtwork()
        alpha = if (motion && next != null) 0.34f else 1f
        if (alpha < 1f) animate().alpha(1f).setDuration(160).start()
        invalidate()
    }

    override fun onSizeChanged(w: Int, h: Int, oldWidth: Int, oldHeight: Int) {
        if (w <= 0 || h <= 0) return
        vertical.shader = LinearGradient(0f, 0f, 0f, h.toFloat(),
            intArrayOf(ink, transparent or 0xAC000000.toInt(), transparent, transparent, ink),
            floatArrayOf(0f, 0.2f, 0.4f, 0.65f, 1f), Shader.TileMode.CLAMP)
        horizontal.shader = LinearGradient(0f, 0f, w.toFloat(), 0f,
            intArrayOf(ink, ink, transparent or 0xC0000000.toInt(), transparent),
            floatArrayOf(0f, 0.32f, 0.5f, 0.75f), Shader.TileMode.CLAMP)
        frameArtwork()
    }

    private fun frameArtwork() {
        val bitmap = image ?: return
        if (width == 0 || height == 0) return
        if (full) {
            val scale = maxOf(height.toFloat() / bitmap.height, width * 0.68f / bitmap.width)
            val top = (height - scale * bitmap.height) / 2f
            frame.set(width - scale * bitmap.width, top, width.toFloat(), height - top)
        } else {
            // Only software-decoded artwork reaches this view. Sample inside the cover edges.
            val highlight = bitmap.getPixel(bitmap.width / 3, bitmap.height / 3)
            ambient.shader = RadialGradient(width * 0.75f, height * 0.47f, width * 0.6f,
                (highlight and 0xFFFFFF) or 0x75000000, transparent, Shader.TileMode.CLAMP)
        }
    }

    override fun onDraw(canvas: Canvas) {
        val bitmap = image ?: return
        if (full) canvas.drawBitmap(bitmap, null, frame, photo) else canvas.drawPaint(ambient)
        canvas.drawPaint(horizontal)
        canvas.drawPaint(vertical)
    }
}
