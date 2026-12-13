package os.yaai.tv

import android.content.res.Resources
import android.graphics.Bitmap
import android.graphics.BitmapFactory
import android.graphics.drawable.BitmapDrawable
import android.os.Handler
import android.os.Looper
import android.os.SystemClock
import android.text.SpannableStringBuilder
import android.text.Spanned
import android.text.style.DynamicDrawableSpan
import android.text.style.ImageSpan
import android.util.LruCache
import java.io.IOException
import java.net.URI
import java.net.URISyntaxException
import kotlin.math.roundToInt
import java.util.concurrent.Executors
import java.util.concurrent.TimeUnit
import okhttp3.OkHttpClient
import okhttp3.Request
import org.json.JSONArray
import org.json.JSONException

// screen: docs/screens/youtube-playback-controls.screen.md#android-tv
private val standardEmoji = Regex("https://www[.]youtube[.]com/s/gaming/emoji/[A-Fa-f0-9]+/emoji_u[A-Fa-f0-9]+(?:_[A-Fa-f0-9]+)*[.]png")

internal fun allowedChatImage(url: String, liveEmoji: Boolean = false): Boolean {
    if (url.length !in 1..2048) return false
    if (liveEmoji && standardEmoji.matches(url)) return true
    val address = try { URI(url) } catch (_: URISyntaxException) { return false }
    return address.scheme == "https" && address.rawAuthority in setOf("yt3.ggpht.com", "yt3.googleusercontent.com") &&
        !address.rawPath.isNullOrBlank() && address.rawFragment == null
}

// screen: docs/screens/youtube-playback-controls.screen.md#android-tv
internal fun emoteBounds(width: Int, height: Int, target: Int): Pair<Int, Int> {
    val scale = minOf(target.toFloat() / height, target * 3f / width)
    return (width * scale).roundToInt().coerceAtLeast(1) to (height * scale).roundToInt().coerceAtLeast(1)
}

// screen: docs/screens/youtube-playback-controls.screen.md#android-tv
/** Only visible rows request images. No chat, account headers or cookies go to either CDN. */
internal class ChatEmotes(betterTtv: Boolean, private val changed: () -> Unit) {
    private class NativeRange
    private val client = OkHttpClient.Builder().followRedirects(false)
        .callTimeout(5, TimeUnit.SECONDS).build()
    private val worker = Executors.newFixedThreadPool(2)
    private val main = Handler(Looper.getMainLooper())
    private var closed = false
    private var codes = emptyMap<String, String>()
    private val pending = mutableSetOf<String>()
    private val retryAfter = LruCache<String, Long>(256)
    // One panel owns up to 8 MiB of successful frames, keyed by the exact public asset URL.
    private val images = object : LruCache<String, Bitmap>(8 * 1024 * 1024) {
        override fun sizeOf(key: String, value: Bitmap) = value.allocationByteCount
    }
    private val refresh = Runnable { if (!closed) changed() }
    private val words = Regex("\\S{1,64}(?=\\s|$)")

    init {
        if (betterTtv) worker.execute {
            val data = read("https://api.betterttv.net/3/cached/emotes/global", 256 * 1024) ?: return@execute
            val rows = try {
                JSONArray(data.toString(Charsets.UTF_8))
            } catch (_: JSONException) {
                return@execute
            }
            val idPattern = Regex("[a-f0-9]{24}")
            val entries = buildMap {
                for (index in 0 until rows.length().coerceAtMost(256)) {
                    val item = rows.optJSONObject(index) ?: continue
                    val id = item.optString("id")
                    val code = item.optString("code")
                    if (idPattern.matches(id) && code.length in 1..64) put(code, id)
                }
            }
            main.post {
                if (!closed) {
                    codes = entries
                    changed()
                }
            }
        }
    }

    private fun read(url: String, limit: Int): ByteArray? = try {
        val request = Request.Builder().url(url).build()
        client.newCall(request).execute().use { response ->
            val source = response.body?.source()
            if (!response.isSuccessful || source == null || source.request(limit + 1L)) null
            else source.readByteArray()
        }
    } catch (_: IOException) {
        null
    }

    private fun decode(url: String): Bitmap? {
        val data = read(url, 512 * 1024) ?: return null
        val bounds = BitmapFactory.Options().apply { inJustDecodeBounds = true }
        BitmapFactory.decodeByteArray(data, 0, data.size, bounds)
        if (bounds.outWidth !in 1..512 || bounds.outHeight !in 1..512) return null
        bounds.inJustDecodeBounds = false
        while (maxOf(bounds.outWidth, bounds.outHeight) / bounds.inSampleSize.coerceAtLeast(1) > 128) {
            bounds.inSampleSize = bounds.inSampleSize.coerceAtLeast(1) * 2
        }
        return BitmapFactory.decodeByteArray(data, 0, data.size, bounds)
    }

    private fun load(url: String) {
        if (closed || pending.size >= 12 || (retryAfter.get(url) ?: 0L) > SystemClock.elapsedRealtime() ||
            !pending.add(url)) return
        worker.execute {
            val frame = decode(url)
            main.post {
                if (!closed) {
                    pending.remove(url)
                    if (frame == null) retryAfter.put(url, SystemClock.elapsedRealtime() + 30_000L)
                    else images.put(url, frame)
                    if (!main.hasCallbacks(refresh)) main.postDelayed(refresh, 32L)
                }
            }
        }
    }

    private fun inlineImage(label: SpannableStringBuilder, start: Int, end: Int, url: String,
                            resources: Resources, height: Int) {
        val image = images.get(url) ?: return load(url)
        val glyph = BitmapDrawable(resources, image)
        val (w, h) = emoteBounds(image.width, image.height, height)
        glyph.setBounds(0, 0, w, h)
        label.setSpan(ImageSpan(glyph, DynamicDrawableSpan.ALIGN_CENTER), start, end, Spanned.SPAN_EXCLUSIVE_EXCLUSIVE)
    }

    fun native(label: SpannableStringBuilder, start: Int, end: Int, url: String, resources: Resources, height: Int,
               liveEmoji: Boolean) {
        if (closed || start < 0 || end <= start || end > label.length || height <= 0) return
        label.setSpan(NativeRange(), start, end, Spanned.SPAN_EXCLUSIVE_EXCLUSIVE)
        if (allowedChatImage(url, liveEmoji)) inlineImage(label, start, end, url, resources, height)
    }

    fun style(label: SpannableStringBuilder, start: Int, resources: Resources, height: Int) {
        if (codes.isEmpty()) return
        for (match in words.findAll(label, start)) {
            val id = codes[match.value] ?: continue
            val from = match.range.first
            if (from > start && !label[from - 1].isWhitespace()) continue
            val end = match.range.last + 1
            if (label.getSpans(from, end, NativeRange::class.java).isNotEmpty()) continue
            inlineImage(label, from, end, "https://cdn.betterttv.net/emote/$id/3x", resources,
                (height * 1.75f).roundToInt())
        }
    }

    fun close() {
        if (closed) return
        closed = true
        // Closing a pooled TLS socket can write a final record.
        client.dispatcher.executorService.execute {
            worker.shutdownNow()
            client.dispatcher.cancelAll()
            client.closePlayback()
        }
        main.removeCallbacks(refresh)
        images.evictAll()
    }
}
