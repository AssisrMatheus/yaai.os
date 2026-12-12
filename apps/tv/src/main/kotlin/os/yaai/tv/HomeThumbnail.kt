package os.yaai.tv

import android.graphics.Bitmap
import android.graphics.Canvas
import android.graphics.Paint
import android.graphics.RectF
import org.json.JSONObject

// screen: docs/screens/tv-home.screen.md#featured-artwork
internal fun wideStill(width: Int, height: Int) = width.toLong() * 100 >= height.toLong() * 145

/** Keep the provider order, probing another matched source only when necessary. */
internal fun homeStill(plans: List<JSONObject>, displayWidth: Int?, current: () -> Boolean): Bitmap? {
    var first: Bitmap? = null
    for (plan in plans) {
        if (!current()) return null
        val image = loadCardImage(plan, displayWidth, current = current) ?: continue
        if (wideStill(image.width, image.height)) return image
        if (displayWidth == null && first == null) first = image
    }
    return first
}

/** Media detail crop. YouTube never uses this path. */
internal fun homeThumbnail(image: Bitmap): Bitmap {
    val width = image.width
    val height = image.height
    val targetHeight = (width * 9 / 16).coerceAtLeast(1)
    if (targetHeight == height) return image
    if (targetHeight < height) {
        val top = (height - targetHeight) / if (height > width) 3 else 2
        return Bitmap.createBitmap(image, 0, top, width, targetHeight)
    }
    val targetWidth = (height * 16 / 9).coerceIn(1, width)
    return Bitmap.createBitmap(image, (width - targetWidth) / 2, 0, targetWidth, height)
}

/** Preserve every authored pixel of a nonstandard video thumbnail. */
internal fun framedVideo(image: Bitmap): Bitmap {
    if (kotlin.math.abs(image.width * 9 - image.height * 16) <= 16) return image
    val width = image.width
    val height = (width * 9 / 16).coerceAtLeast(1)
    val result = Bitmap.createBitmap(width, height, Bitmap.Config.ARGB_8888)
    val canvas = Canvas(result)
    val ink = Paint(Paint.FILTER_BITMAP_FLAG)
    val bounds = RectF(0f, 0f, width.toFloat(), height.toFloat())
    canvas.drawBitmap(diffuse(image, 12), null, bounds, ink)
    val scale = minOf(1f, height.toFloat() / image.height)
    bounds.inset((width - image.width * scale) / 2, (height - image.height * scale) / 2)
    canvas.drawBitmap(image, null, bounds, ink)
    return result
}
