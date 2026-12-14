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
import java.time.Year
import java.util.concurrent.Executors
import java.util.concurrent.TimeUnit
import kotlin.random.Random
import okhttp3.Call
import okhttp3.HttpUrl.Companion.toHttpUrlOrNull
import okhttp3.OkHttpClient
import okhttp3.Request
import org.json.JSONException
import org.json.JSONObject

private const val HOLD_MS = 30_000L
private const val DISSOLVE_MS = 4_000L
private const val RETRY_MS = 8_000L
private const val PHOTO_LIMIT = 96L * 1024 * 1024
private const val SEARCH_LIMIT = 2L * 1024L * 1024
private const val DRIFT = .045f

// screen: docs/screens/tv-screensaver.screen.md#behaviours
internal enum class OrbitMove { NATIVE, IN, LEFT, FIT, DIAGONAL, OUT, RIGHT, DETAIL }

internal data class Framing(val scale: Float, val x: Float, val y: Float)

internal fun framing(move: OrbitMove, w: Int, h: Int, width: Int, height: Int, progress: Float,
                     focusX: Float = 0f, focusY: Float = 0f): Framing {
    val sx = width.toFloat() / w
    val sy = height.toFloat() / h
    val fit = minOf(sx, sy, 1f)
    val cover = maxOf(sx, sy).coerceAtMost(1f)
    val t = progress * progress * (3f - 2f * progress)
    val scale = when (move) {
        OrbitMove.NATIVE -> 1f
        OrbitMove.FIT -> fit
        OrbitMove.DETAIL -> cover * (1f - DRIFT * (1.5f - t))
        OrbitMove.IN -> cover * (1f - DRIFT * (1f - t))
        OrbitMove.OUT -> cover * (1f - DRIFT * t)
        else -> if (sx >= 1f) 1f - DRIFT else (cover * (1f + DRIFT * 2)).coerceAtMost(1f)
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
}

private const val PAGE_SIZE = 100
private const val SEARCH_WINDOW = 10_000
private const val SEARCH = "https://images-api.nasa.gov/search?media_type=image"

// screen: docs/screens/tv-screensaver.screen.md#data
private class NasaArchive(private val context: Context) {
    private val client by lazy { OkHttpClient.Builder().followRedirects(false).callTimeout(30, TimeUnit.SECONDS).build() }
    private val images = ArrayDeque<String>()
    private val years = ArrayDeque<Int>()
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

    // A global search only exposes the first 10,000 results. Rotate through the archive by
    // year as well, including the entire early collection and an open-ended latest bucket.
    private fun page(): JSONObject? {
        if (years.isEmpty()) {
            val allYears = (1959..Year.now().value).toList() + 0
            years.addAll(allYears.shuffled())
        }
        val year = years.removeFirst()
        val range = when (year) {
            0 -> ""
            1959 -> "&year_end=1959"
            Year.now().value -> "&year_start=$year"
            else -> "&year_start=$year&year_end=$year"
        }
        val url = SEARCH + range
        val total = collection("$url&page_size=1")?.getJSONObject("metadata")?.getInt("total_hits") ?: return null
        if (total <= 0) return null
        val page = 1 + Random.nextInt(minOf(SEARCH_WINDOW, total)) / PAGE_SIZE
        return collection("$url&page=$page&page_size=$PAGE_SIZE")
    }

    private fun rendition(item: JSONObject, output: TvOutput): String? {
        val links = item.optJSONArray("links") ?: return null
        var best: String? = null
        var area = Long.MAX_VALUE
        var original: String? = null
        for (i in 0 until links.length()) {
            val link = links.optJSONObject(i) ?: continue
            val url = link.optString("href").toHttpUrlOrNull() ?: continue
            if (url.host != "images-assets.nasa.gov" || (url.port != 80 && url.port != 443) ||
                !url.encodedPath.startsWith("/image/") || url.username.isNotEmpty() || url.password.isNotEmpty()) continue
            val secure = url.newBuilder().scheme("https").port(443).build().toString()
            val w = link.optInt("width")
            val h = link.optInt("height")
            if (link.optString("rel") == "canonical" && (w == 0 || h == 0)) original = secure
            if (output.accepts(w, h) && w.toLong() * h < area) {
                best = secure
                area = w.toLong() * h
            }
        }
        return best ?: original
    }

    private fun search(output: TvOutput) {
        val items = page()?.getJSONArray("items") ?: return
        val matches = (0 until items.length()).mapNotNull { index ->
            items.optJSONObject(index)?.let { rendition(it, output) }
        }
        images.addAll(matches.distinct().shuffled().take(4))
    }

    // Stream potentially large originals to private scratch space. Check actual dimensions
    // before allocating pixels, then decode only the resolution the display can use.
    private fun download(url: String, output: TvOutput): Bitmap? = request(url, PHOTO_LIMIT) { body ->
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
                val w = info.size.width
                val h = info.size.height
                if (!output.accepts(w, h)) throw IOException("Image smaller than TV output")
                val cover = maxOf(output.width.toDouble() / w, output.height.toDouble() / h)
                val scale = minOf(1.0, cover * (1 + 2 * DRIFT),
                    2.0 * maxOf(output.width, output.height) / maxOf(w, h))
                decoder.setTargetSize(kotlin.math.ceil(w * scale).toInt(), kotlin.math.ceil(h * scale).toInt())
                decoder.allocator = ImageDecoder.ALLOCATOR_SOFTWARE
            }
        } finally {
            file.delete()
        }
    }

    fun next(output: TvOutput): Bitmap? {
        try {
            if (images.isEmpty()) search(output)
            while (images.isNotEmpty() && !stopped) {
                val url = images.removeFirst()
                try {
                    download(url, output)?.let { return it }
                } catch (_: IOException) {
                    // A missing rendition must not interrupt the current picture.
                }
            }
        } catch (_: IOException) {
            return null
        } catch (_: JSONException) {
            return null
        }
        return null
    }
}

// screen: docs/screens/tv-screensaver.screen.md#behaviours
internal class OrbitPhotos(context: Context, attrs: AttributeSet?) : View(context, attrs) {
    private data class Frame(val bitmap: Bitmap, val move: OrbitMove, val start: Long, val focus: Pair<Float, Float>?)
    private val worker = Executors.newSingleThreadExecutor()
    private val handler = Handler(Looper.getMainLooper())
    private val archive = NasaArchive(context)
    private val paint = Paint(Paint.FILTER_BITMAP_FLAG)
    private val bounds = RectF()
    private var previous: Frame? = null
    private var current: Frame? = null
    private var moving = true
    private var ready: (() -> Unit)? = null
    private var index = OrbitMove.IN.ordinal

    fun start(animate: Boolean, loaded: (() -> Unit)? = null) {
        ready = loaded
        moving = animate
        post { if (isAttachedToWindow) fetch() }
    }

    private fun fetch() {
        val mode = display?.mode
        val output = TvOutput(maxOf(width, mode?.physicalWidth ?: 0), maxOf(height, mode?.physicalHeight ?: 0))
        val move = if (moving) OrbitMove.entries[index] else OrbitMove.FIT
        worker.execute {
            val photo = archive.next(output)
            val focus = if (move == OrbitMove.DETAIL) photo?.lightCentre() else null
            handler.post {
                if (!isAttachedToWindow) return@post
                if (photo == null) {
                    handler.postDelayed(::fetch, RETRY_MS)
                    return@post
                }
                val delay = (current?.start ?: 0L) + HOLD_MS - SystemClock.uptimeMillis()
                handler.postDelayed({
                    previous = current
                    index = (index + 1) % OrbitMove.entries.size
                    current = Frame(photo, move, SystemClock.uptimeMillis(), focus)
                    ready?.invoke()
                    ready = null
                    invalidate()
                    if (moving) handler.postDelayed(::fetch, DISSOLVE_MS)
                }, if (current == null) 0L else delay.coerceAtLeast(0L))
            }
        }
    }

    override fun onDetachedFromWindow() {
        handler.removeCallbacksAndMessages(null)
        animate().cancel()
        worker.shutdownNow()
        archive.stop()
        super.onDetachedFromWindow()
    }

    override fun onDraw(canvas: Canvas) {
        val frame = current ?: return
        val now = SystemClock.uptimeMillis()
        val age = now - frame.start
        val t = if (moving) (age.toFloat() / DISSOLVE_MS).coerceAtMost(1f) else 1f
        if (t < 1f) previous?.let { drawFrame(canvas, it, now, 255) } else previous = null
        drawFrame(canvas, frame, now, (255 * t * t * (3f - 2f * t)).toInt())
        if (moving && age < HOLD_MS + DISSOLVE_MS) postInvalidateOnAnimation()
    }

    private fun drawFrame(canvas: Canvas, frame: Frame, now: Long, opacity: Int) {
        val bitmap = frame.bitmap
        val progress = ((now - frame.start).toFloat() / (HOLD_MS + DISSOLVE_MS)).coerceAtMost(1f)
        val pose = framing(frame.move, bitmap.width, bitmap.height, width, height, progress,
            frame.focus?.first ?: 0f, frame.focus?.second ?: 0f)
        bounds.set(pose.x, pose.y, pose.x + bitmap.width * pose.scale, pose.y + bitmap.height * pose.scale)
        // Dissolve the letterbox too, so the outgoing photo never snaps out at the edges.
        if (previous != null && opacity < 255) {
            canvas.save()
            canvas.clipOutRect(bounds)
            canvas.drawColor(Color.argb(opacity, 0, 0, 0))
            canvas.restore()
        }
        paint.alpha = opacity
        canvas.drawBitmap(bitmap, null, bounds, paint)
    }
}

// screen: docs/screens/tv-home.screen.md#featured-artwork
internal class OrbitBackdrop(context: Context, attrs: AttributeSet) : android.widget.FrameLayout(context, attrs) {
    var requestedMotion: () -> Boolean? = { null }
    private var animation: Boolean? = null
    private var showing = false
    private val begin = Runnable {
        val moving = animation ?: return@Runnable
        val photos = OrbitPhotos(context, null)
        photos.background = android.graphics.drawable.ColorDrawable(context.getColor(R.color.background))
        photos.foreground = context.getDrawable(R.drawable.orbit_dim)
        photos.alpha = 0f
        addView(photos, LayoutParams(LayoutParams.MATCH_PARENT, LayoutParams.MATCH_PARENT))
        photos.start(moving) {
            if (moving) photos.animate().alpha(1f).setDuration(DISSOLVE_MS).start()
            else photos.alpha = 1f
        }
    }

    // Let transient gaps between selections settle before starting a network request.
    fun refresh() {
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
