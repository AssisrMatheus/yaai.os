package os.yaai.tv

import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Test

// spec: docs/specs/live-tv.spec.md#playback
class StreamBadgesTest {
    @Test fun resolutionFollowsTheActualVideo() {
        assertEquals("4K", streamResolution(3840, 2160))
        assertEquals("1080p", streamResolution(1920, 1080))
        assertEquals("720p", streamResolution(1280, 720))
        assertNull(streamResolution(-1, -1))
    }

    @Test fun sourceRateWinsOverEstimatesAndUnknownRatesStayHidden() {
        assertEquals(60, streamRate(59.94f, 30))
        assertEquals(30, streamRate(29.97f, 60))
        assertNull(streamRate(-1f, 0))
    }

    @Test fun cadenceRequiresStableTimestampsAndResetsOnDiscontinuity() {
        val samples = StreamCadence()
        repeat(24) { samples.observe(it * 16683L, -1f) }
        assertEquals(0, samples.rate)
        samples.observe(24 * 16683L, -1f)
        assertEquals(60, samples.rate)
        samples.observe(0, -1f)
        assertEquals(0, samples.rate)
        repeat(24) { samples.observe((it + 1) * 33367L, -1f) }
        assertEquals(30, samples.rate)
    }
}
