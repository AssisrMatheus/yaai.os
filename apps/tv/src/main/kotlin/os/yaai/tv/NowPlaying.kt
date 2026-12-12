package os.yaai.tv

import android.graphics.Bitmap
import android.graphics.Color
import android.graphics.ImageDecoder
import android.graphics.drawable.GradientDrawable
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
internal fun sleeveRequest(media: String, image: String, header: String, value: String): Request? {
    val origin = media.toHttpUrlOrNull() ?: return null
    val target = image.toHttpUrlOrNull() ?: return null
    if (!permitted(origin, target, authenticated = true)) return null
    val path = target.encodedPath
    val url = when (header) {
        "Authorization" -> {
            if (!path.contains("/Items/") || !path.endsWith("/Images/Primary")) return null
            target.newBuilder().addQueryParameter("maxWidth", "768").build()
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

// screen: docs/screens/now-playing.screen.md
internal class NowPlaying(private val layer: View) {
    private val panel = layer.findViewById<ViewStub>(R.id.musicStub).inflate()
    private var pending: Call? = null

    fun show(plan: JSONObject, worker: Executor) {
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
                val shade = Color.rgb(Color.red(tint) / 3, Color.green(tint) / 3, Color.blue(tint) / 3)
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

    fun close() {
        pending?.cancel()
        pending = null
    }

    private fun decode(call: Call): Bitmap? = call.execute().use { response ->
        if (!response.isSuccessful) return null
        val body = response.body ?: return null
        if (body.contentLength() > COVER_LIMIT || body.contentType()?.type != "image") return null
        val source = body.source()
        if (source.request(COVER_LIMIT + 1)) return null
        val data = source.readByteArray()
        if (data.isEmpty()) return null
        ImageDecoder.decodeBitmap(ImageDecoder.createSource(ByteBuffer.wrap(data))) { decoder, info, _ ->
            val edge = maxOf(info.size.width, info.size.height)
            if (edge > 16384 || info.isAnimated) throw IOException("Unsupported cover")
            decoder.setTargetSampleSize((edge + 767) / 768)
            decoder.allocator = ImageDecoder.ALLOCATOR_SOFTWARE
        }
    }
}
