package os.yaai.tv

import android.content.res.Resources
import android.graphics.Bitmap
import android.graphics.BitmapFactory
import android.graphics.drawable.BitmapDrawable
import android.os.Handler
import android.os.Looper
import android.text.SpannableStringBuilder
import android.text.Spanned
import android.text.style.ImageSpan
import java.io.IOException
import java.util.concurrent.Executors
import java.util.concurrent.TimeUnit
import okhttp3.OkHttpClient
import okhttp3.Request
import org.json.JSONArray
import org.json.JSONException

// screen: docs/screens/youtube-playback-controls.screen.md#android-tv
/** A private per-panel image loader. Public catalogue IDs are the only dynamic URL parts. */
internal class ChatEmotes(private val changed: () -> Unit) {
    private val client = OkHttpClient.Builder().followRedirects(false)
        .callTimeout(5, TimeUnit.SECONDS).build()
    private val worker = Executors.newSingleThreadExecutor()
    private val main = Handler(Looper.getMainLooper())
    private var closed = false
    private var codes = emptyMap<String, String>()
    private val requested = mutableSetOf<String>()
    private val images = mutableMapOf<String, Bitmap>()
    private val words = Regex("\\S{1,64}(?=\\s|$)")

    init {
        worker.execute {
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

    private fun load(id: String) {
        if (closed || requested.size >= 64 || !requested.add(id)) return
        worker.execute {
            val data = read("https://cdn.betterttv.net/emote/$id/2x", 512 * 1024) ?: return@execute
            val bounds = BitmapFactory.Options().apply { inJustDecodeBounds = true }
            BitmapFactory.decodeByteArray(data, 0, data.size, bounds)
            if (bounds.outWidth !in 1..256 || bounds.outHeight !in 1..128) return@execute
            val frame = BitmapFactory.decodeByteArray(data, 0, data.size) ?: return@execute
            main.post {
                if (!closed) {
                    images[id] = frame
                    changed()
                }
            }
        }
    }

    fun style(label: SpannableStringBuilder, start: Int, resources: Resources, height: Int) {
        if (codes.isEmpty()) return
        for (match in words.findAll(label, start)) {
            val id = codes[match.value] ?: continue
            val from = match.range.first
            if (from > start && !label[from - 1].isWhitespace()) continue
            val image = images[id]
            if (image == null) load(id)
            else {
                val glyph = BitmapDrawable(resources, image)
                val width = (height * image.width / image.height).coerceIn(1, height * 3)
                glyph.setBounds(0, 0, width, height)
                label.setSpan(ImageSpan(glyph, ImageSpan.ALIGN_BASELINE), from, match.range.last + 1,
                    Spanned.SPAN_EXCLUSIVE_EXCLUSIVE)
            }
        }
    }

    fun close() {
        closed = true
        worker.shutdownNow()
        client.dispatcher.cancelAll()
        client.closePlayback()
        images.clear()
    }
}
