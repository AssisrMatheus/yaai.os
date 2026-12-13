package os.yaai.tv

import android.app.Instrumentation
import android.content.Intent
import android.os.Bundle
import android.os.SystemClock
import android.view.View
import android.widget.TextView
import androidx.media3.datasource.ByteArrayDataSource
import androidx.media3.datasource.DataSource
import java.nio.ByteBuffer
import java.nio.ByteOrder

// spec: docs/specs/android-video.spec.md#device-dialogue-check
// The public lookup is real. Only local PCM reaches Media3, without a viewer or history session.
@androidx.annotation.OptIn(androidx.media3.common.util.UnstableApi::class)
internal fun Instrumentation.checkPromotions(args: Bundle): Bundle {
    System.loadLibrary("yaai_tv")
    val video = requireNotNull(args.getString("video"))
    val seconds = requireNotNull(args.getString("seconds")).toInt()
    require(seconds in 1..4000)
    val positions = requireNotNull(args.getString("positions")).split(',').map { it.toLong() }
    val size = seconds * 8000
    val pcm = ByteBuffer.allocate(44 + size).order(ByteOrder.LITTLE_ENDIAN)
        .put("RIFF".toByteArray()).putInt(size + 36).put("WAVEfmt ".toByteArray())
        .putInt(16).putShort(1).putShort(1).putInt(8000).putInt(8000).putShort(1).putShort(8)
        .put("data".toByteArray()).putInt(size).array()
    pcm.fill(0x80.toByte(), 44)
    val host = startActivitySync(Intent(targetContext, VisionGallery::class.java)
        .putExtra("case", "playback").addFlags(Intent.FLAG_ACTIVITY_NEW_TASK))
    val community = Community()
    lateinit var player: VideoSurface
    lateinit var clock: PlaybackClock
    lateinit var timeline: PlaybackTimeline
    lateinit var notice: View
    fun awaitState(test: () -> Boolean) {
        val deadline = SystemClock.uptimeMillis() + 10000
        while (SystemClock.uptimeMillis() < deadline) {
            var ready = false
            runOnMainSync { ready = test() }
            if (ready) return
            SystemClock.sleep(50)
        }
        error("Playback condition timed out")
    }
    val result = Bundle()
    try {
        runOnMainSync {
            val layer = host.findViewById<View>(android.R.id.content)
            timeline = layer.findViewById(R.id.timeline)
            timeline.bands = emptyList()
            notice = layer.findViewById(R.id.sponsorNotice)
            player = VideoSurface(host, layer.findViewById(R.id.picture), null, 0, "youtube", "",
                DataSource.Factory { ByteArrayDataSource(pcm) }) {}
            clock = PlaybackClock(layer) { player }
            community.start(video, layer)
            player.open("https://fixture.invalid/segments.wav", null, emptyMap(), 0)
            clock.refresh()
        }
        awaitState { player.playing && player.seekable && timeline.bands.isNotEmpty() }
        for (position in positions) {
            runOnMainSync { player.seekTo(position) }
            awaitState { player.playing && player.positionMs in position..position + 1000 }
            runOnMainSync {
                val band = timeline.bands.first { !it.mute && position >= it.startMs && position < it.endMs }
                check(community.skip(player) && notice.visibility == View.VISIBLE)
                check(kotlin.math.abs(player.positionMs - band.endMs) < 100)
                clock.refresh()
                val text = host.findViewById<TextView>(R.id.clock).text.toString()
                check(text.contains('('))
                result.putString("seek-$position", text)
            }
        }
        SystemClock.sleep(3500)
        runOnMainSync { check(notice.visibility == View.VISIBLE) }
        awaitState { notice.visibility == View.GONE }
        runOnMainSync { player.seekTo(positions.first()) }
        awaitState { player.playing && player.positionMs in positions.first()..positions.first() + 1000 }
        runOnMainSync { check(!community.skip(player)) }
        result.putString("promotions", "passed")
        return result
    } finally {
        runOnMainSync {
            community.close()
            clock.stop()
            player.release()
            host.finish()
        }
    }
}
