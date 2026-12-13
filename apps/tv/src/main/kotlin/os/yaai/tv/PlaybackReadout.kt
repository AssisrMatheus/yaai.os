package os.yaai.tv

import android.text.format.DateUtils
import android.view.View
import android.widget.TextView

// screen: docs/screens/youtube-playback-controls.screen.md#android-tv
// screen: docs/screens/now-playing.screen.md#behaviours
internal data class PlaybackTime(val position: Long, val duration: Long, val live: Boolean, val behind: Boolean)

internal data class PlaybackReadout(val time: PlaybackTime, val maximum: Int, val elapsed: Int, val buffered: Int)

internal fun playbackReadout(position: Long, duration: Long, buffered: Long, live: Boolean, offset: Long, behind: Boolean, liveWindow: Long = 0): PlaybackReadout {
    val maximum = (if (live) liveWindow else duration).coerceIn(0, Int.MAX_VALUE.toLong()).toInt()
    val time = when {
        live -> PlaybackTime(if (behind) offset.coerceAtLeast(0) / 1000 else 0, 0, true, behind)
        maximum == 0 -> PlaybackTime(0, 0, false, false)
        else -> PlaybackTime(position.coerceIn(0, duration) / 1000, duration / 1000, false, false)
    }
    return PlaybackReadout(time, maximum, position.coerceIn(0, maximum.toLong()).toInt(),
        buffered.coerceIn(0, maximum.toLong()).toInt())
}

internal fun playbackRefreshNeeded(visible: Boolean, hide: Boolean, jumpShown: Boolean, behind: Boolean) =
    visible == hide || visible && jumpShown != behind

// The seek preview takes exclusive ownership of the bar until it commits or cancels.
@androidx.annotation.OptIn(androidx.media3.common.util.UnstableApi::class)
internal class PlaybackClock(private val layer: View, private val requireSeekable: Boolean = false, private val source: () -> VideoSurface?) {
    private val bar = layer.findViewById<PlaybackTimeline>(R.id.timeline)
    private val clock = layer.findViewById<TextView>(R.id.clock)
    private var last: PlaybackTime? = null
    private var lastBands = emptyList<SponsorBand>()
    private var previewing = false
    private val sample = Runnable { refresh(previewing) }

    fun stop() {
        layer.removeCallbacks(sample)
    }

    fun refresh(preview: Boolean = false) {
        previewing = preview
        stop()
        val player = source()
        if (player == null) {
            bar.visibility = View.VISIBLE
            bar.isEnabled = false
            bar.max = 0
            bar.progress = 0
            bar.secondaryProgress = 0
            clock.text = ""
            bar.stateDescription = null
            last = null
            return
        }
        val live = player.live
        val value = playbackReadout(player.positionMs, player.durationMs, player.bufferedMs,
            live, if (live) player.liveOffsetMs else 0, live && player.behind, if (live) player.seekRangeMs else 0)
        bar.visibility = if (live && value.maximum == 0) View.INVISIBLE else View.VISIBLE
        bar.isEnabled = value.maximum > 0 && (!requireSeekable || player.seekable)
        if (bar.max != value.maximum) bar.max = value.maximum
        if (!preview && bar.progress != value.elapsed) bar.progress = value.elapsed
        if (bar.secondaryProgress != value.buffered) bar.secondaryProgress = value.buffered
        if (last != value.time || lastBands !== bar.bands || bar.stateDescription == null && value.maximum > 0) {
            last = value.time
            lastBands = bar.bands
            val adjusted = if (live) null else lastBands.durationWithoutSkips(value.maximum)
            clock.text = when {
                value.time.behind -> layer.resources.getString(R.string.live_offset, DateUtils.formatElapsedTime(value.time.position))
                value.time.live -> layer.resources.getString(R.string.live)
                value.maximum == 0 -> ""
                adjusted != null -> layer.resources.getString(R.string.time_with_skips,
                    DateUtils.formatElapsedTime(value.time.position), DateUtils.formatElapsedTime(value.time.duration),
                    DateUtils.formatElapsedTime(adjusted / 1000))
                else -> layer.resources.getString(R.string.time_pair, DateUtils.formatElapsedTime(value.time.position),
                    DateUtils.formatElapsedTime(value.time.duration))
            }
            if (!preview) bar.stateDescription = clock.text.takeIf { value.maximum > 0 }
        }
        layer.postDelayed(sample, if (player.playing && !value.time.live) 100L else 350L)
    }
}
