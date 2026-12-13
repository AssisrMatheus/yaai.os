package os.yaai.tv

import android.graphics.Bitmap
import android.os.Handler
import android.os.Looper
import android.util.LruCache
import android.view.View
import android.widget.ImageView
import java.io.IOException
import java.net.URI
import java.net.URISyntaxException
import java.util.concurrent.Executors
import java.util.concurrent.TimeUnit
import okhttp3.Call
import okhttp3.OkHttpClient
import okhttp3.Request

// screen: docs/screens/livestreams.screen.md
internal fun streamArtwork(address: String): Boolean {
    if (address.length !in 1..2048) return false
    val uri = try { URI(address) } catch (_: URISyntaxException) { return false }
    if (uri.scheme != "https" || uri.isOpaque || uri.rawFragment != null) return false
    if (uri.normalize() != uri || uri.path.split('/').contains("..")) return false
    val path = uri.rawPath ?: return false
    return when (uri.rawAuthority) {
        "static-cdn.jtvnw.net" -> path.startsWith("/previews-ttv/") || path.startsWith("/ttv-boxart/")
        "i.ytimg.com", "i1.ytimg.com", "i2.ytimg.com", "i3.ytimg.com", "i4.ytimg.com", "img.youtube.com" ->
            path.startsWith("/vi/") || path.startsWith("/vi_live/")
        else -> false
    }
}

// screen: docs/screens/livestreams.screen.md
/** Only YouTube wraps widescreen previews in padded 4:3 containers. */
internal fun streamBitmap(host: String, bytes: ByteArray): Bitmap? =
    if (host == "static-cdn.jtvnw.net") cardBitmap(bytes, 640)
    else videoBitmap(bytes, 640)?.let(::framedVideo)

// screen: docs/screens/livestreams.screen.md
/** One page owns the bitmap budget. Recycled and offscreen views release their requests. */
internal class StreamsArt(private val motion: () -> Boolean) {
    private val main = Handler(Looper.getMainLooper())
    private val workers = Executors.newFixedThreadPool(3)
    private val client by lazy {
        OkHttpClient.Builder().followRedirects(false).callTimeout(6, TimeUnit.SECONDS).build()
    }
    private val images = object : LruCache<String, Bitmap>(8 * 1024 * 1024) {
        override fun sizeOf(key: String, value: Bitmap) = value.allocationByteCount
    }
    private class Load {
        val targets = mutableSetOf<ImageView>()
        @Volatile var call: Call? = null
        @Volatile var cancelled = false
        fun cancel() {
            cancelled = true
            call?.cancel()
        }
    }
    private val pending = mutableMapOf<String, Load>()

    fun slot(view: ImageView) {
        view.addOnAttachStateChangeListener(object : View.OnAttachStateChangeListener {
            override fun onViewAttachedToWindow(v: View) = request(view)
            override fun onViewDetachedFromWindow(v: View) = release(view)
        })
    }

    fun bind(view: ImageView, address: String) {
        if (view.tag == address && (view.drawable is android.graphics.drawable.BitmapDrawable || pending[address]?.targets?.contains(view) == true)) return
        release(view)
        view.tag = address
        view.scaleType = ImageView.ScaleType.CENTER_INSIDE
        view.setImageResource(R.drawable.player_live)
        if (view.isAttachedToWindow) request(view)
    }

    private fun release(view: ImageView) {
        view.animate().cancel()
        view.alpha = 1f
        view.setImageDrawable(null)
        val key = view.tag as? String ?: return
        val load = pending[key] ?: return
        load.targets.remove(view)
        if (load.targets.isEmpty()) pending.remove(key)?.cancel()
    }

    private fun request(view: ImageView) {
        val key = view.tag as? String ?: return
        if (key.isEmpty() || workers.isShutdown) return
        images.get(key)?.let { view.scaleType = ImageView.ScaleType.FIT_CENTER; view.setImageBitmap(it); return }
        pending[key]?.let { it.targets.add(view); return }
        val load = Load()
        load.targets.add(view)
        pending[key] = load
        workers.execute {
            if (load.cancelled) return@execute
            val image = read(key, load)
            main.post {
                if (pending[key] !== load) return@post
                pending.remove(key)
                if (image == null) return@post
                images.put(key, image)
                for (target in load.targets) {
                    target.scaleType = ImageView.ScaleType.FIT_CENTER
                    target.setImageBitmap(image)
                    if (motion()) {
                        target.alpha = 0.6f
                        target.animate().alpha(1f).setInterpolator(browseEase)
                            .setDuration(target.resources.getInteger(R.integer.art_arrival).toLong()).start()
                    }
                }
            }
        }
    }

    // screen: docs/screens/tv-home.screen.md#featured-artwork
    fun preview(address: String, publish: (Bitmap) -> Unit) {
        workers.execute {
            val image = read(address, Load()) ?: return@execute
            main.post { publish(image) }
        }
    }

    private fun read(address: String, load: Load): Bitmap? {
        if (!streamArtwork(address)) return null
        return try {
            val call = client.newCall(Request.Builder().url(address).build())
            load.call = call
            if (load.cancelled) return null
            call.execute().use { response ->
                val body = response.body ?: return null
                if (!response.isSuccessful || body.contentType()?.type != "image") return null
                val source = body.source()
                if (source.request(2L * 1024 * 1024 + 1) || load.cancelled) return null
                streamBitmap(response.request.url.host, source.readByteArray())
            }
        } catch (_: IOException) {
            null
        } catch (_: IllegalArgumentException) {
            null
        }
    }

    fun clear() {
        pending.values.forEach { it.cancel() }
        pending.clear()
        images.evictAll()
    }

    fun destroy() {
        clear()
        workers.shutdownNow()
        main.removeCallbacksAndMessages(null)
    }
}
