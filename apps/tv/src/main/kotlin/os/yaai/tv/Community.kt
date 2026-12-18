package os.yaai.tv

import android.graphics.Bitmap
import android.os.Handler
import android.os.Looper
import android.view.View
import java.util.concurrent.Executors
import java.util.concurrent.atomic.AtomicLong
import org.json.JSONObject

private val youtubeVideoId = Regex("[A-Za-z0-9_-]{11}")

// screen: docs/screens/youtube-home.screen.md#behaviours
internal fun youtubeMiddleFrame(id: String, enabled: Boolean, live: Boolean): String? {
    if (!enabled || live || !youtubeVideoId.matches(id)) return null
    return "https://i.ytimg.com/vi/$id/hq2.jpg"
}

// screen: docs/screens/youtube-home.screen.md
internal class Community {
    private external fun job(video: Boolean, id: Long, start: Boolean)
    private external fun sponsors(id: Long, video: String): String
    private external fun sponsored(id: Long, video: String): Int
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
    private var bands = emptyList<SponsorBand>()
    private var notice: View? = null
    private val hideNotice = Runnable { notice?.visibility = View.GONE }

    // screen: docs/screens/youtube-playback-controls.screen.md#android-tv
    fun start(video: String, layer: View) {
        stop()
        notice = layer.findViewById(R.id.sponsorNotice)
        val token = ids.incrementAndGet()
        recording = token
        job(true, token, true)
        playback.execute {
            if (recording != token) return@execute
            val ranges = org.json.JSONArray(sponsors(token, video))
            val received = List(ranges.length()) { i ->
                val range = ranges.getJSONArray(i)
                SponsorBand(range.getDouble(0) * 1000, range.getDouble(1) * 1000,
                    if (range.isNull(2)) null else range.getDouble(2) * 1000, range.getBoolean(3))
            }
            main.post {
                if (recording == token) {
                    bands = received
                    layer.findViewById<PlaybackTimeline>(R.id.timeline).bands = received
                }
            }
        }
    }

    fun stop() {
        main.removeCallbacks(hideNotice)
        notice?.visibility = View.GONE
        notice = null
        if (recording != 0L) job(true, recording, false)
        recording = 0L
        bands = emptyList()
    }

    @androidx.annotation.OptIn(androidx.media3.common.util.UnstableApi::class)
    fun skip(player: VideoSurface, beforeSeek: () -> Unit = {}): Boolean {
        if (recording == 0L) return false
        val duration = player.durationMs.coerceAtMost(Int.MAX_VALUE.toLong()).toInt()
        val position = player.positionMs
        val end = if (player.playing && !player.live && duration > 0 && player.seekable)
            target(recording, position / 1000.0, duration / 1000.0) else 0.0
        val destination = if (end > 0) (end * 1000).toLong().coerceAtMost(duration.toLong()) else position
        player.mutePromotion(!player.live && bands.mutedAt(destination, duration))
        if (end <= 0.0) return false
        beforeSeek() // Media3 may report buffering synchronously.
        player.seekTo(destination)
        main.removeCallbacks(hideNotice)
        notice?.visibility = View.VISIBLE
        main.postDelayed(hideNotice, 4000)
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
            if (!result.isNull("title")) {
                val title = youtubeTitle(result.getString("title"), submitted = true)
                main.post { if (current() && token == grid) render(title, null) }
            }
            if (!current() || result.isNull("frame") || token != grid) return@execute
            val bytes = frame(token, result.getString("frame"))
            if (!current() || token != grid || bytes.isEmpty()) return@execute
            val picture = cardBitmap(bytes, 640)?.let(::framedVideo) ?: return@execute
            main.post { if (current() && token == grid) render(null, picture) }
        }
    }

    // screen: docs/screens/tv-search.screen.md#filters
    /**
     * Whether a paid promotion is reported for a result. Answers null when the lookup failed.
     * A grid that moved on first drops the lookup, so the caller may ask again.
     */
    fun sponsored(video: String, dropped: () -> Unit, publish: (Boolean?) -> Unit) {
        if (grid == 0L) {
            grid = ids.incrementAndGet()
            job(false, grid, true)
        }
        val token = grid
        artwork.execute {
            val answer = if (token == grid) sponsored(token, video) else -1
            main.post { if (answer < 0 && token != grid) dropped() else publish(when (answer) { 1 -> true; 0 -> false; else -> null }) }
        }
    }

    fun close() {
        stop()
        clear()
        playback.shutdownNow()
        artwork.shutdownNow()
    }
}
