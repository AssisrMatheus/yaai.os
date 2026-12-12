package os.yaai.tv

import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test

// spec: docs/specs/android-video.spec.md#playback-diagnostics
class PlaybackTraceTest {
    @Test fun firstFrameAndReadyAreMeasuredOnceAcrossSeeks() {
        val lines = mutableListOf<String>()
        val trace = PlaybackTrace(100, lines::add)
        trace.buffering()
        trace.ready(220)
        trace.picture(250)
        trace.buffering()
        trace.ready(400)
        trace.picture(420)
        trace.finish(800, 3840, 2160, 44, 3, 2)
        assertEquals(2, lines.size)
        assertTrue(lines.first().matches(Regex("""\d{4}-\d\d-\d\dT\d\d:\d\d:\d\d\.\d{3}Z debug tv.playback first frame operation=\d+ elapsed_ms=150""")))
        assertTrue(lines.last().endsWith("elapsed_ms=700 ready_ms=120 first_frame_ms=150 buffer_events=1 width=3840 height=2160 rendered=44 dropped=3 max_burst=2"))
    }

    @Test fun missingDecoderCountersStayUnknown() {
        val lines = mutableListOf<String>()
        PlaybackTrace(1, lines::add).finish(2, 0, 0, -1, -1, -1)
        assertTrue(lines.single().endsWith("elapsed_ms=1 ready_ms=-1 first_frame_ms=-1 buffer_events=0 width=0 height=0 rendered=-1 dropped=-1 max_burst=-1"))
    }
}
