package os.yaai.tv

import android.graphics.Bitmap
import android.os.Handler
import android.os.Looper
import java.util.concurrent.Executors
import java.util.concurrent.atomic.AtomicLong
import org.json.JSONObject

// screen: docs/screens/youtube-home.screen.md
internal class Community {
    private external fun job(video: Boolean, id: Long, start: Boolean)
    private external fun sponsors(id: Long, video: String)
    private external fun target(id: Long, position: Double, duration: Double): Double
    private external fun branding(id: Long, video: String): String
    private external fun frame(id: Long, address: String): ByteArray

    private companion object {
        val ids = AtomicLong()
    }

    private val main = Handler(Looper.getMainLooper())
    private val artwork = Executors.newFixedThreadPool(2)
    private val playback = Executors.newSingleThreadExecutor()
    @Volatile private var grid = 0L
    @Volatile private var recording = 0L

    fun start(video: String) {
        stop()
        val token = ids.incrementAndGet()
        recording = token
        job(true, token, true)
        playback.execute { if (recording == token) sponsors(token, video) }
    }

    fun stop() {
        if (recording != 0L) job(true, recording, false)
        recording = 0L
    }

    @androidx.annotation.OptIn(androidx.media3.common.util.UnstableApi::class)
    fun skip(player: VideoSurface): Boolean {
        if (recording == 0L || !player.playing || player.live || player.durationMs <= 0L) return false
        val end = target(recording, player.positionMs / 1000.0, player.durationMs / 1000.0)
        if (end <= 0.0) return false
        player.seekTo((end * 1000).toLong().coerceAtMost(player.durationMs))
        return true
    }

    fun clear() {
        if (grid != 0L) job(false, grid, false)
        grid = 0L
    }

    fun replace(video: String, current: () -> Boolean, render: (String?, Bitmap?) -> Unit) {
        if (grid == 0L) {
            grid = ids.incrementAndGet()
            job(false, grid, true)
        }
        val token = grid
        artwork.execute {
            if (!current() || token != grid) return@execute
            val data = branding(token, video)
            if (data.isEmpty() || token != grid) return@execute
            val result = JSONObject(data)
            if (!result.isNull("title")) main.post {
                if (current() && token == grid) render(result.getString("title"), null)
            }
            if (!current() || result.isNull("frame") || token != grid) return@execute
            val bytes = frame(token, result.getString("frame"))
            if (!current() || token != grid || bytes.isEmpty()) return@execute
            val picture = cardBitmap(bytes, 640) ?: return@execute
            main.post { if (current() && token == grid) render(null, picture) }
        }
    }

    fun close() {
        stop()
        clear()
        playback.shutdownNow()
        artwork.shutdownNow()
    }
}
