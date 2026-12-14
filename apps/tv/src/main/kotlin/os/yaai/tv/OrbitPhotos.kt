package os.yaai.tv

import android.content.Context
import android.graphics.Bitmap
import android.graphics.Canvas
import android.graphics.Color
import android.graphics.Paint
import android.graphics.RectF
import android.os.Handler
import android.os.Looper
import android.os.SystemClock
import android.util.AttributeSet
import android.view.View
import java.io.IOException
import java.util.concurrent.Executors
import java.util.concurrent.TimeUnit
import okhttp3.Call
import okhttp3.OkHttpClient
import okhttp3.Request
import org.json.JSONException
import org.json.JSONObject

private const val HOLD_MS = 30_000L
private const val DISSOLVE_MS = 4_000L
private const val RETRY_MS = 8_000L
private const val PHOTO_LIMIT = 6L * 1024 * 1024
private const val SEARCH_LIMIT = 1024L * 1024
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
private class EarthArchive {
    private val client by lazy { OkHttpClient.Builder().followRedirects(false).callTimeout(15, TimeUnit.SECONDS).build() }
    private val ids = ArrayDeque<String>()
    private val missions = Regex("iss[0-9]{3}e[0-9]{5,7}", RegexOption.IGNORE_CASE)
    private val astronauts = setOf("Matthew Dominick", "Reid Wiseman", "Rick Mastracchio", "Mike Fossum",
        "Scott Kelly", "Karen Nyberg", "Steve Swanson", "Terry Virts", "Don Pettit", "Jonny Kim", "Zena Cardman")
    private val topics = listOf("aurora", "earth%20at%20night", "sunrise").shuffled()
    private var topic = 0
    @Volatile private var pending: Call? = null
    @Volatile private var stopped = false

    fun stop() {
        stopped = true
        pending?.cancel()
    }

    private fun read(url: String, limit: Long): ByteArray? {
        val call = client.newCall(Request.Builder().url(url).build())
        pending = call
        if (stopped) return null
        return call.execute().use { response ->
            val body = response.body ?: return null
            if (!response.isSuccessful || body.contentLength() > limit) return null
            val source = body.source()
            if (source.request(limit + 1)) return null
            source.readByteArray().takeIf { it.isNotEmpty() }
        }
    }

    private fun search() {
        val query = topics[topic]
        topic = (topic + 1) % topics.size
        val bytes = read("https://images-api.nasa.gov/search?q=$query&media_type=image&center=JSC", SEARCH_LIMIT) ?: return
        val items = JSONObject(bytes.decodeToString()).getJSONObject("collection").getJSONArray("items")
        val matches = (0 until items.length()).mapNotNull { index ->
            val data = items.optJSONObject(index)?.optJSONArray("data")?.optJSONObject(0) ?: return@mapNotNull null
            data.optString("nasa_id").takeIf {
                missions.matches(it) && data.optString("center") == "JSC" &&
                    data.optString("photographer") in astronauts && data.optString("secondary_creator").isBlank()
            }
        }
        ids.addAll(matches.distinct().shuffled().take(4))
    }

    fun next(limit: Int): Bitmap? {
        try {
            if (ids.isEmpty()) search()
            val id = ids.removeFirstOrNull() ?: return null
            val size = if (limit > 1920) "orig" else "large"
            val base = "https://images-assets.nasa.gov/image/$id/$id~"
            val data = read("$base$size.jpg", PHOTO_LIMIT)
                ?: (if (size == "orig") read("${base}large.jpg", PHOTO_LIMIT) else null) ?: return null
            return cardBitmap(data, limit)
        } catch (_: IOException) {
            return null
        } catch (_: JSONException) {
            return null
        }
    }
}

// screen: docs/screens/tv-screensaver.screen.md#behaviours
internal class OrbitPhotos(context: Context, attrs: AttributeSet) : View(context, attrs) {
    private data class Frame(val bitmap: Bitmap, val move: OrbitMove, val start: Long, val focus: Pair<Float, Float>?)
    private val worker = Executors.newSingleThreadExecutor()
    private val handler = Handler(Looper.getMainLooper())
    private val archive = EarthArchive()
    private val paint = Paint(Paint.FILTER_BITMAP_FLAG)
    private val bounds = RectF()
    private var previous: Frame? = null
    private var current: Frame? = null
    private var moving = true
    private var index = OrbitMove.IN.ordinal

    fun start(animate: Boolean) {
        moving = animate
        post { if (isAttachedToWindow) fetch() }
    }

    private fun fetch() {
        val limit = maxOf(width, height).coerceIn(1920, 3840)
        val move = if (moving) OrbitMove.entries[index] else OrbitMove.FIT
        worker.execute {
            val photo = archive.next(limit)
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
                    invalidate()
                    if (moving) handler.postDelayed(::fetch, DISSOLVE_MS)
                }, if (current == null) 0L else delay.coerceAtLeast(0L))
            }
        }
    }

    override fun onDetachedFromWindow() {
        handler.removeCallbacksAndMessages(null)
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
