package os.yaai.tv

import android.graphics.Bitmap
import android.graphics.Color
import android.graphics.ImageDecoder
import android.graphics.drawable.GradientDrawable
import android.text.SpannableString
import android.text.Spanned
import android.text.style.ForegroundColorSpan
import android.widget.ProgressBar
import android.view.View
import android.view.ViewStub
import android.widget.ImageView
import android.widget.TextView
import java.io.IOException
import java.nio.ByteBuffer
import java.util.concurrent.Executor
import java.util.concurrent.TimeUnit
import okhttp3.Call
import okhttp3.HttpUrl.Companion.toHttpUrlOrNull
import okhttp3.OkHttpClient
import okhttp3.Request
import org.json.JSONObject

private const val COVER_LIMIT = 4L * 1024 * 1024

// spec: docs/specs/tv-library.spec.md#browse
private val sleeves = OkHttpClient.Builder().followRedirects(false)
    .callTimeout(8, TimeUnit.SECONDS).build()

/** Fetch only the canonical library artwork path on the verified playback origin. */
internal fun sleeveRequest(media: String, image: String, header: String, value: String, original: Boolean = false): Request? {
    val origin = media.toHttpUrlOrNull() ?: return null
    val target = image.toHttpUrlOrNull() ?: return null
    if (!permitted(origin, target, authenticated = true)) return null
    val path = target.encodedPath
    val url = when (header) {
        "Authorization" -> {
            if (!path.contains("/Items/") ||
                !(path.endsWith("/Images/Primary") || path.endsWith("/Images/Backdrop/0") || path.endsWith("/Images/Logo"))) return null
            if (original) target else target.newBuilder().addQueryParameter("maxWidth", "768").build()
        }
        "X-Plex-Token" -> if (path.startsWith("/library/metadata/")) target else return null
        else -> return null
    }
    return try {
        Request.Builder().url(url).header(header, value).build()
    } catch (_: IllegalArgumentException) {
        null
    }
}

// screen: docs/screens/now-playing.screen.md#behaviours
internal data class LyricContext(val cue: Int, val previous: String?, val next: String?) {
    // The duration boundary can clear both neighbors without advancing the cue.
    fun stepFrom(last: LyricContext?): Int? = if (this == last) null else cue - (last?.cue ?: cue)
}

// screen: docs/screens/now-playing.screen.md
internal class NowPlaying(private val layer: View, private val motion: Boolean = true) {
    private val accent = VisionAccent(layer.context)
    private val panel = layer.findViewById<ViewStub>(R.id.musicStub).inflate()
    private var pending: Call? = null

    fun show(plan: JSONObject, worker: Executor) {
        accent.tintCanvas(panel)
        layer.findViewById<View>(R.id.videoTitle).visibility = View.GONE
        layer.findViewById<View>(R.id.strip).background = null
        listOf(R.id.artist to "artist", R.id.song to "title", R.id.album to "album").forEach { (id, key) ->
            panel.findViewById<TextView>(id).apply {
                text = if (plan.isNull(key)) "" else plan.getString(key)
                if (text.isBlank()) visibility = View.GONE
            }
        }
        val title = plan.getString("title")
        panel.findViewById<TextView>(R.id.initial).text = title.substring(0,
            title.offsetByCodePoints(0, if (title.isEmpty()) 0 else 1))
        if (plan.isNull("cover")) return
        val request = sleeveRequest(plan.getString("video"), plan.getString("cover"),
            plan.getString("header"), plan.getString("value")) ?: return
        val call = sleeves.newCall(request)
        pending = call
        worker.execute {
            val bitmap = try {
                decode(call)
            } catch (_: IOException) {
                null
            } catch (_: IllegalArgumentException) {
                null
            }
            val tint = bitmap?.let { Bitmap.createScaledBitmap(it, 1, 1, true).getPixel(0, 0) }
            layer.post {
                if (pending !== call) return@post
                pending = null
                if (bitmap == null || tint == null) return@post
                val base = panel.context.getColor(R.color.background)
                val hue = accent.atmosphere(tint)
                val shade = Color.rgb(Color.red(hue) / 3, Color.green(hue) / 3, Color.blue(hue) / 3)
                panel.background = GradientDrawable(GradientDrawable.Orientation.TL_BR, intArrayOf(shade, base))
                panel.findViewById<ImageView>(R.id.cover).apply {
                    clipToOutline = true
                    setImageBitmap(bitmap)
                    visibility = View.VISIBLE
                }
                panel.findViewById<View>(R.id.initial).visibility = View.GONE
            }
        }
    }

    var reading = false
        private set
    private var available = false
    private var loading = false
    private var fetching = false
    private var revision = 0L
    private var previous = ""
    private val line = panel.findViewById<TextView>(R.id.lyric)
    private val verse = listOf(panel.findViewById<TextView>(R.id.lyricPrevious), line,
        panel.findViewById<TextView>(R.id.lyricNext))
    private var occurrence: LyricContext? = null
    private val progress = panel.findViewById<ProgressBar>(R.id.lineProgress)

    fun toggleLyrics() {
        revision++
        reading = !reading
        loading = reading
        available = false
        previous = ""
        occurrence = null
        for (item in verse) {
            item.animate().cancel()
            item.translationY = 0f
            item.alpha = 1f
            item.text = ""
        }
        line.setTextColor(line.context.getColor(R.color.foreground))
        panel.findViewById<View>(R.id.credits).visibility = if (reading) View.GONE else View.VISIBLE
        panel.findViewById<View>(R.id.verse).visibility = if (reading) View.VISIBLE else View.GONE
        line.setText(R.string.lyric_loading)
        progress.visibility = View.INVISIBLE
    }

    // spec: docs/specs/tv-library.spec.md#lyrics
    fun updateLyrics(worker: Executor, clock: Long, duration: Long, lookup: (String, Long, Long) -> JSONObject) {
        if (!reading || fetching || (!loading && !available)) return
        val request = revision
        val initial = loading
        fetching = true
        worker.execute {
            val result = lookup(if (initial) "lyrics" else "cue", clock, duration)
            layer.post {
                fetching = false
                if (revision != request) return@post
                loading = false
                val kind = result.optString("kind")
                available = kind == "line" || kind == "gap"
                if (!available) {
                    line.setText(R.string.lyric_missing)
                    progress.visibility = View.INVISIBLE
                    return@post
                }
                if (initial) return@post // Use a fresh clock after the network round trip.
                renderCue(result)
            }
        }
    }

    fun renderCue(result: JSONObject) {
        val cue = LyricContext(result.optInt("cue"), result.opt("previous") as? String, result.opt("next") as? String)
        val step = cue.stepFrom(occurrence)
        if (step != null) {
            occurrence = cue
            verse.first().text = cue.previous
            verse.last().text = cue.next
            val move = motion && (step == 1 || step == -1) && line.height > 0
            val duration = line.resources.getInteger(R.integer.lyric_arrival).toLong()
            verse.forEachIndexed { index, item ->
                item.animate().cancel()
                val resting = if (index == 1) 1f else 0.58f
                if (move) {
                    item.translationY = step * line.height.toFloat()
                    item.alpha = when (index + step) {
                        1 -> 1f
                        0, 2 -> 0.58f
                        else -> 0f
                    }
                    item.animate().translationY(0f).alpha(resting).setDuration(duration)
                        .setInterpolator(android.view.animation.AccelerateDecelerateInterpolator()).start()
                } else {
                    item.translationY = 0f
                    item.alpha = resting
                }
            }
        }
        val text = result.optString("text").ifEmpty { line.context.getString(R.string.lyric_gap) }
        val word = result.optJSONArray("word")
        val start = word?.optInt(0, -1) ?: -1
        val end = word?.optInt(1, -1) ?: -1
        val key = "$start/$end/$text"
        if (key != previous) {
            previous = key
            val highlight = start >= 0 && end > start && end <= text.length
            line.setTextColor(line.context.getColor(if (highlight) R.color.credit else R.color.foreground))
            line.text = if (!highlight) text else SpannableString(text).apply {
                setSpan(ForegroundColorSpan(accent.primary), start, end, Spanned.SPAN_EXCLUSIVE_EXCLUSIVE)
                setSpan(android.text.style.UnderlineSpan(), start, end, Spanned.SPAN_EXCLUSIVE_EXCLUSIVE)
            }
        }
        val fraction = result.optDouble("progress", -1.0)
        progress.visibility = if (fraction in 0.0..1.0) View.VISIBLE else View.INVISIBLE
        progress.progress = (fraction * 1000).toInt()
    }

    fun close() {
        verse.forEach { it.animate().cancel() }
        revision++
        pending?.cancel()
        pending = null
    }
}

private fun decode(call: Call, limit: Int = 768): Bitmap? = call.execute().use { response ->
    if (!response.isSuccessful) return null
    val body = response.body ?: return null
    if (body.contentLength() > COVER_LIMIT || body.contentType()?.type != "image") return null
    val source = body.source()
    if (source.request(COVER_LIMIT + 1)) return null
    val data = source.readByteArray()
    if (data.isEmpty()) return null
    cardBitmap(data, limit)
}

// spec: docs/specs/tv-library.spec.md#browse
internal fun cardBitmap(data: ByteArray, limit: Int): Bitmap? = try {
    ImageDecoder.decodeBitmap(ImageDecoder.createSource(ByteBuffer.wrap(data))) { decoder, info, _ ->
        val edge = maxOf(info.size.width, info.size.height)
        if (edge > 16384 || info.isAnimated) throw IOException("Unsupported cover")
        if (edge > limit) {
            val size = info.size
            decoder.setTargetSize((size.width * limit / edge).coerceAtLeast(1),
                (size.height * limit / edge).coerceAtLeast(1))
        }
        decoder.allocator = ImageDecoder.ALLOCATOR_SOFTWARE
    }
} catch (_: IOException) {
    null
} catch (_: IllegalArgumentException) {
    null
}

// spec: docs/specs/tv-library.spec.md#browse
internal fun loadCardImage(plan: JSONObject, displayWidth: Int? = null, landscape: Boolean = false, current: () -> Boolean): Bitmap? {
    val order = if (landscape) listOf("fallback", "cover") else listOf("cover", "fallback")
    for (field in order) {
        if (!current()) return null
        val address = plan.opt(field) as? String ?: continue
        val request = sleeveRequest(plan.getString("origin"), address,
            plan.getString("header"), plan.getString("value"), original = displayWidth != null) ?: continue
        val image = try {
            decode(sleeves.newCall(request), displayWidth ?: 640)
        } catch (_: IOException) {
            null
        } catch (_: IllegalArgumentException) {
            null
        }
        if (image != null) return image
    }
    return null
}

// spec: docs/specs/tv-library.spec.md#browse
internal fun loadTitleLogo(plan: JSONObject): Bitmap? {
    val address = plan.opt("logo") as? String ?: return null
    val request = sleeveRequest(plan.getString("origin"), address, plan.getString("header"), plan.getString("value")) ?: return null
    val image = try {
        decode(sleeves.newCall(request), 640)
    } catch (_: IOException) {
        null
    } catch (_: IllegalArgumentException) {
        null
    } ?: return null
    if (!image.hasAlpha() || image.width < 2 * image.height) return null
    val pixels = IntArray(image.width * image.height)
    image.getPixels(pixels, 0, image.width, 0, 0, image.width, image.height)
    return image.takeIf { readableLogo(pixels) }
}
