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
internal class TileArt(resources: Resources, image: Bitmap, val diffusion: Bitmap? = null) : BitmapDrawable(resources, image) {
    private val radius = 10f * resources.displayMetrics.density
    private val frame = RectF()
    private val pixels = BitmapShader(image, Shader.TileMode.CLAMP, Shader.TileMode.CLAMP)
    private val brush = Paint(Paint.ANTI_ALIAS_FLAG or Paint.FILTER_BITMAP_FLAG).apply { shader = pixels }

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
    }
}
