package os.yaai.tv

import android.content.Context
import android.graphics.Bitmap
import android.graphics.Canvas
import android.graphics.Color
import android.graphics.ImageDecoder
import android.graphics.Paint
import android.graphics.RectF
import android.os.Handler
import android.os.Looper
import android.os.SystemClock
import android.util.AttributeSet
import android.view.View
import java.io.File
import java.io.IOException
import java.util.concurrent.Executors
import java.util.concurrent.TimeUnit
import okhttp3.Call
import okhttp3.HttpUrl.Companion.toHttpUrlOrNull
import okhttp3.OkHttpClient
import okhttp3.Request
import org.json.JSONException
import org.json.JSONObject

private const val HOLD_MS = 30_000L
internal const val DISSOLVE_MS = 4_000L
private const val RETRY_MS = 8_000L
private const val PHOTO_LIMIT = 96L * 1024 * 1024
private const val SEARCH_LIMIT = 2L * 1024L * 1024
private const val DRIFT = .045f

// screen: docs/screens/tv-screensaver.screen.md#behaviours
internal enum class OrbitMove { NATIVE, IN, LEFT, COVER, DIAGONAL, OUT, RIGHT, DETAIL }

internal data class Framing(val scale: Float, val x: Float, val y: Float)

internal fun framing(move: OrbitMove, w: Int, h: Int, width: Int, height: Int, progress: Float,
                     focusX: Float = 0f, focusY: Float = 0f): Framing {
    val sx = width.toFloat() / w
    val sy = height.toFloat() / h
    val cover = maxOf(sx, sy).coerceAtMost(1f)
    val t = progress * progress * (3f - 2f * progress)
    val scale = when (move) {
        OrbitMove.NATIVE -> 1f
        OrbitMove.COVER -> cover
        OrbitMove.DETAIL -> (cover * (1f + DRIFT * (1f + t))).coerceAtMost(1f)
        OrbitMove.IN -> (cover * (1f + DRIFT * t)).coerceAtMost(1f)
        OrbitMove.OUT -> (cover * (1f + DRIFT * (1f - t))).coerceAtMost(1f)
        else -> (cover * (1f + DRIFT * 2)).coerceAtMost(1f)
    }
    val halfX = (width - w * scale) / 2f
    val halfY = (height - h * scale) / 2f
    val dx = minOf(kotlin.math.abs(halfX), width * DRIFT)
    val dy = minOf(kotlin.math.abs(halfY), height * DRIFT)
    val sweep = 2f * t - 1f
    return when (move) {
        OrbitMove.LEFT -> Framing(scale, halfX - sweep * dx, halfY)
        OrbitMove.RIGHT -> Framing(scale, halfX + sweep * dx, halfY)
        OrbitMove.DIAGONAL -> Framing(scale, halfX + sweep * dx, halfY - sweep * dy)
        OrbitMove.DETAIL -> Framing(scale, halfX - t * dx * focusX, halfY - t * dy * focusY)
        else -> Framing(scale, halfX, halfY)
    }
}

// Sample a sparse grid on the decoder thread. Weight bright details such as the sunlit limb.
private fun Bitmap.lightCentre(): Pair<Float, Float> {
    var total = 0f
    var x = 0f
    var y = 0f
    val grid = 24
    for (row in 0 until grid) for (col in 0 until grid) {
        val u = (col + .5f) / grid
        val v = (row + .5f) / grid
        val pixel = getPixel((width * u).toInt(), (height * v).toInt())
        val light = (Color.red(pixel) + Color.green(pixel) + Color.blue(pixel)).toFloat()
        val weight = light * light
        total += weight
        x += weight * (u - .5f)
        y += weight * (v - .5f)
    }
    fun offset(sum: Float) = (4f * sum / total.coerceAtLeast(1f)).coerceIn(-1f, 1f)
    return offset(x) to offset(y)
}

// screen: docs/screens/tv-screensaver.screen.md#data
internal data class TvOutput(val width: Int, val height: Int) {
    fun accepts(w: Int, h: Int) = w >= width && h >= height

    // screen: docs/screens/tv-screensaver.screen.md#lifecycle
    fun decodeSize(w: Int, h: Int, canvas: TvOutput): TvOutput? {
        if (!accepts(w, h) || canvas.width <= 0 || canvas.height <= 0) return null
        val cover = maxOf(canvas.width.toDouble() / w, canvas.height.toDouble() / h)
        val scale = minOf(1.0, cover * (1 + 2 * DRIFT),
            2.0 * maxOf(canvas.width, canvas.height) / maxOf(w, h))
        if (scale < cover) return null
        return TvOutput(kotlin.math.ceil(w * scale).toInt(), kotlin.math.ceil(h * scale).toInt())
    }
}

private const val SEARCH = "https://images-api.nasa.gov/search?media_type=image&nasa_id="

// screen: docs/screens/tv-screensaver.screen.md#data
// Review the image itself before adding an ID. Even planet searches return people and labs.
private val astronomyIds = listOf(
    "a-sky-view-of-earth-from-suomi-npp_16611703184_o", "PIA18033", "PIA11066",
    "art002e023710", "art002e023506", "iss043e010521", "PIA09235", "PIA15232", "PIA22946",
    "PIA05036", "art002e004438", "PIA00340", "PIA07872", "PIA11141", "PIA03161",
    "PIA07873", "PIA03162", "PIA03158", "PIA00481", "PIA00008", "PIA00271",
    "PIA25440", "PIA23687", "PIA04921", "PIA09579", "PIA25165", "PIA14417",
    "PIA03606", "PIA09178", "PIA25433", "PIA13014", "PIA15415", "PIA14415",
    "PIA13118", "PIA15413", "PIA19821", "PIA14096", "PIA13123", "PIA16438",
    "PIA13121", "PIA09263", "PIA20468", "PIA09262", "PIA13843", "PIA06909",
    "PIA06908", "ctb1cgpsvla", "PIA14872", "PIA13119", "PIA15480", "PIA17563",
    "PIA17566", "PIA14871",
)

// Look for a straight change from a black margin to image content. A planet's curved
// limb or scattered stars should not turn a naturally dark sky into a rejected frame.
internal fun hasBlackBorder(width: Int, height: Int, pixel: (Int, Int) -> Int): Boolean {
    fun barred(depth: Int, length: Int, read: (Int, Int) -> Int): Boolean {
        val samples = 32
        for (offset in 0 until depth / 3 step maxOf(1, depth / 512)) {
            var lit = 0
            for (i in 0 until samples) {
                val rgb = read(offset, (2 * i + 1) * length / (2 * samples))
                if ((rgb and 255) > 16 || ((rgb shr 8) and 255) > 16 || ((rgb shr 16) and 255) > 16) lit++
            }
            if (lit > 1) return offset > 0 && lit >= samples / 2
        }
        return false
    }
    return barred(width, height, pixel) || barred(width, height) { x, y -> pixel(width - 1 - x, y) } ||
        barred(height, width) { y, x -> pixel(x, y) } || barred(height, width) { y, x -> pixel(x, height - 1 - y) }
}

// screen: docs/screens/tv-screensaver.screen.md#data
internal fun nasaCredit(data: JSONObject): String? =
    listOf("photographer", "secondary_creator")
        .mapNotNull { (data.opt(it) as? String)?.trim()?.takeIf(String::isNotEmpty) }
        .distinct()
        .joinToString(" · ")
        .ifEmpty { null }

private data class Rendition(val url: String, val credit: String?)
private data class NasaPhoto(val bitmap: Bitmap, val credit: String?)

// screen: docs/screens/tv-screensaver.screen.md#data
private class NasaArchive(private val context: Context) {
    private val client by lazy { OkHttpClient.Builder().followRedirects(false).callTimeout(30, TimeUnit.SECONDS).build() }
    private val images = ArrayDeque<String>()
    @Volatile private var pending: Call? = null
    @Volatile private var stopped = false

    fun stop() {
        stopped = true
        pending?.cancel()
    }

    private fun <T> request(url: String, limit: Long, read: (okhttp3.ResponseBody) -> T?): T? {
        val call = client.newCall(Request.Builder().url(url).build())
        pending = call
        if (stopped) return null
        return call.execute().use { response ->
            val body = response.body ?: return null
            if (!response.isSuccessful || body.contentLength() > limit) return null
            read(body)
        }
    }

    private fun collection(url: String) = request(url, SEARCH_LIMIT) { body ->
        val source = body.source()
        if (source.request(SEARCH_LIMIT + 1)) null
        else JSONObject(source.readUtf8()).getJSONObject("collection")
    }

    private fun rendition(id: String, output: TvOutput): Rendition? {
        val item = collection(SEARCH + id)?.getJSONArray("items")?.optJSONObject(0) ?: return null
        val data = item.optJSONArray("data")?.optJSONObject(0) ?: return null
        if (data.optString("nasa_id") != id) return null
        val links = item.optJSONArray("links") ?: return null
        var best: String? = null
        var area = Long.MAX_VALUE
        var hasRoom = false
        var original: String? = null
        for (i in 0 until links.length()) {
            val link = links.optJSONObject(i) ?: continue
            val url = link.optString("href").toHttpUrlOrNull() ?: continue
            if (url.host != "images-assets.nasa.gov" || (url.port != 80 && url.port != 443) ||
                !url.encodedPath.startsWith("/image/$id/") || url.username.isNotEmpty() || url.password.isNotEmpty()) continue
            val secure = url.newBuilder().scheme("https").port(443).build().toString()
            val w = link.optInt("width")
            val h = link.optInt("height")
            if (link.optString("rel") == "canonical" && (w == 0 || h == 0)) original = secure
            if (!output.accepts(w, h)) continue
            val room = w >= output.width * (1 + 2 * DRIFT) && h >= output.height * (1 + 2 * DRIFT)
            if ((room && !hasRoom) || (room == hasRoom && w.toLong() * h < area)) {
                hasRoom = room
                best = secure
                area = w.toLong() * h
            }
        }
        return Rendition(best ?: original ?: return null, nasaCredit(data))
    }

    // Stream potentially large originals to private scratch space. Check actual dimensions
    // before allocating pixels, then decode only the resolution the display can use.
    private fun download(url: String, output: TvOutput, canvas: TvOutput): Bitmap? = request(url, PHOTO_LIMIT) { body ->
        val file = File.createTempFile("orbit", null, context.cacheDir)
        try {
            file.outputStream().use { out ->
                val input = body.byteStream()
                val buffer = ByteArray(64 * 1024)
                var remaining = PHOTO_LIMIT
                while (!stopped) {
                    val count = input.read(buffer)
                    if (count < 0) break
                    remaining -= count
                    if (remaining < 0) return@request null
                    out.write(buffer, 0, count)
                }
            }
            if (stopped || file.length() == 0L) return@request null
            ImageDecoder.decodeBitmap(ImageDecoder.createSource(file)) { decoder, info, _ ->
                val size = output.decodeSize(info.size.width, info.size.height, canvas)
                    ?: throw IOException("Image does not fit TV output or decode budget")
                decoder.setTargetSize(size.width, size.height)
                decoder.allocator = ImageDecoder.ALLOCATOR_SOFTWARE
            }
        } finally {
            file.delete()
        }
    }

    fun next(output: TvOutput, canvas: TvOutput): NasaPhoto? {
        if (images.isEmpty()) images.addAll(astronomyIds.shuffled())
        repeat(minOf(4, images.size)) {
            if (stopped) return null
            try {
                val source = rendition(images.removeFirst(), output) ?: return@repeat
                val photo = download(source.url, output, canvas) ?: return@repeat
                if (!hasBlackBorder(photo.width, photo.height, photo::getPixel)) return NasaPhoto(photo, source.credit)
                photo.recycle()
            } catch (_: IOException) {
                // Keep the current picture through a missing rendition or network failure.
            } catch (_: JSONException) {
                // Skip malformed catalogue entries.
            }
        }
        return null
    }
}

// screen: docs/screens/tv-screensaver.screen.md#behaviours
internal class OrbitPhotos(context: Context, attrs: AttributeSet?) : android.widget.FrameLayout(context, attrs) {
    private val worker = Executors.newSingleThreadExecutor()
    private val handler = Handler(Looper.getMainLooper())
    private val archive = NasaArchive(context)
    private var moving = true
    private var ready: (() -> Unit)? = null
    var onPresented: ((String?) -> Unit)? = null
    private var index = OrbitMove.IN.ordinal
    private var nextAt = 0L
    private var duskAvailable = true
    var primary = context.viewerPrimary()
        set(value) {
            field = value
            for (i in 0 until childCount) (getChildAt(i) as? DuskView)?.primary = value
        }

    fun start(animate: Boolean, loaded: (() -> Unit)? = null) {
        ready = loaded
        moving = animate
        post { if (isAttachedToWindow) fetch() }
    }

    private fun fetch() {
        val scene = if (duskAvailable) drawDusk(kotlin.random.Random.Default) else null
        if (scene != null) {
            // Prepare live frames just before presentation. Only photos need network lead time.
            handler.postAtTime({ showDusk(scene) }, nextAt)
            return
        }
        val mode = display?.mode
        val canvas = TvOutput(width, height)
        val output = TvOutput(maxOf(width, mode?.physicalWidth ?: 0), maxOf(height, mode?.physicalHeight ?: 0))
        val move = if (moving) OrbitMove.entries[index] else OrbitMove.COVER
        worker.execute {
            val photo = archive.next(output, canvas)
            val focus = if (move == OrbitMove.DETAIL) photo?.bitmap?.lightCentre() else null
            handler.post {
                if (!isAttachedToWindow) return@post
                if (photo == null) handler.postDelayed(::fetch, RETRY_MS)
                else handler.postAtTime({
                    index = (index + 1) % OrbitMove.entries.size
                    val frame = PhotoView(context, photo.bitmap, move, focus, moving)
                    addView(frame)
                    present(frame, photo.credit)
                }, nextAt)
            }
        }
    }

    private fun showDusk(scene: DuskScene) {
        lateinit var frame: DuskView
        var presented = false
        frame = DuskView(context, scene, moving, primary, {
            presented = true
            present(frame)
        }, {
            duskAvailable = false
            if (!presented) {
                removeView(frame)
                fetch()
            }
        })
        frame.alpha = 0f
        addView(frame)
    }

    private fun present(frame: View, credit: String? = null) {
        nextAt = SystemClock.uptimeMillis() + HOLD_MS
        onPresented?.invoke(credit)
        ready?.invoke()
        ready = null
        if (!moving) {
            frame.alpha = 1f
            if (childCount > 1) removeViewAt(0)
            if (onPresented != null) fetch()
            return
        }
        frame.alpha = 0f
        frame.animate().alpha(1f).setDuration(DISSOLVE_MS).start()
        handler.postDelayed({
            if (childCount > 1) removeViewAt(0)
            fetch()
        }, DISSOLVE_MS)
    }

    override fun onDetachedFromWindow() {
        handler.removeCallbacksAndMessages(null)
        animate().cancel()
        worker.shutdownNow()
        archive.stop()
        super.onDetachedFromWindow()
    }
}

@android.annotation.SuppressLint("ViewConstructor") // Created only for a decoded photograph, never inflated.
private class PhotoView(
    context: Context, val bitmap: Bitmap, val move: OrbitMove,
    val focus: Pair<Float, Float>?, val moving: Boolean
) : View(context) {
    private val start = SystemClock.uptimeMillis()
    private val paint = Paint(Paint.FILTER_BITMAP_FLAG)
    private val bounds = RectF()

    override fun onDraw(canvas: Canvas) {
        val progress = ((SystemClock.uptimeMillis() - start).toFloat() / (HOLD_MS + DISSOLVE_MS)).coerceAtMost(1f)
        val pose = framing(move, bitmap.width, bitmap.height, width, height, progress,
            focus?.first ?: 0f, focus?.second ?: 0f)
        bounds.set(pose.x, pose.y, pose.x + bitmap.width * pose.scale, pose.y + bitmap.height * pose.scale)
        canvas.drawBitmap(bitmap, null, bounds, paint)
        if (moving && progress < 1f) postInvalidateOnAnimation()
    }
}

// screen: docs/screens/tv-home.screen.md#featured-artwork
internal class OrbitBackdrop(context: Context, attrs: AttributeSet) : android.widget.FrameLayout(context, attrs) {
    var requestedMotion: () -> Boolean? = { null }
    var primary: Int? = null
        set(value) {
            field = value
            updatePalette()
        }

    private fun updatePalette() {
        (getChildAt(0) as? OrbitPhotos)?.primary = primary ?: context.viewerPrimary()
    }
    private var animation: Boolean? = null
    private var showing = false
    private val begin = Runnable {
        val moving = animation ?: return@Runnable
        val photos = OrbitPhotos(context, null)
        photos.background = android.graphics.drawable.ColorDrawable(context.getColor(R.color.background))
        photos.foreground = context.getDrawable(R.drawable.orbit_dim)
        photos.alpha = 0f
        addView(photos, LayoutParams(LayoutParams.MATCH_PARENT, LayoutParams.MATCH_PARENT))
        updatePalette()
        photos.start(moving) {
            val opacity = if (id == R.id.orbit_backdrop) 1f else .55f
            if (moving) photos.animate().alpha(opacity).setDuration(DISSOLVE_MS).start()
            else photos.alpha = opacity
        }
    }

    // Let transient gaps between selections settle before starting a network request.
    fun refresh() {
        updatePalette()
        val next = if (showing && hasWindowFocus()) requestedMotion() else null
        if (next == animation) return
        animation = next
        removeCallbacks(begin)
        removeAllViews()
        if (next != null) postDelayed(begin, resources.getInteger(R.integer.collection_slide).toLong())
    }

    override fun onVisibilityAggregated(isVisible: Boolean) {
        super.onVisibilityAggregated(isVisible)
        showing = isVisible
        refresh()
    }

    override fun onWindowFocusChanged(hasWindowFocus: Boolean) {
        super.onWindowFocusChanged(hasWindowFocus)
        refresh()
    }
}
