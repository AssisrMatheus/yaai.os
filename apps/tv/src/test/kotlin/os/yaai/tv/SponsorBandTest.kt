package os.yaai.tv

import org.junit.Assert.assertFalse
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test

// screen: docs/screens/youtube-playback-controls.screen.md#android-tv
class SponsorBandTest {
    @Test fun muteFollowsPositionAcrossRewindAndNeverShortensPlayback() {
        val bands = listOf(SponsorBand(1000.0, 4000.0, 10000.0, mute = true))
        assertFalse(bands.mutedAt(999, 10000))
        assertTrue(bands.mutedAt(1000, 10000))
        assertFalse(bands.mutedAt(4000, 10000))
        assertTrue(bands.mutedAt(3200, 10000))
        assertFalse(bands.mutedAt(3200, 15000))
        assertFalse(bands.mutedAt(3200, 0))
        assertEquals(null, bands.durationWithoutSkips(10000))
    }

    @Test fun adjustedDurationCountsOverlapsOnceAndClipsAtTheEnd() {
        val bands = listOf(SponsorBand(0.0, 10000.0, 60000.0),
            SponsorBand(1000.0, 4000.0, null), SponsorBand(2000.0, 3000.0, null),
            SponsorBand(3000.0, 5000.0, null), SponsorBand(4000.0, 8000.0, null, mute = true),
            SponsorBand(9000.0, 12000.0, null))
        assertEquals(5000L, bands.durationWithoutSkips(10000))
        assertFalse(bands.mutedAt(2000, 10000))
        assertEquals(null, bands.durationWithoutSkips(0))
    }

    @Test fun acceptsUnknownCutAndMatchesSkipperTolerance() {
        val band = SponsorBand(1000.0, 5000.0, 120000.0)
        assertTrue(band.appliesTo(118000))
        assertFalse(band.appliesTo(117999))
        assertFalse(band.appliesTo(122001))
        assertTrue(band.copy(recordedMs = null).appliesTo(3000))
    }

    @Test fun ignoresUnknownDurationAndOutsideRanges() {
        val band = SponsorBand(1000.0, 5000.0, null)
        assertFalse(band.appliesTo(0))
        assertFalse(band.appliesTo(1000))
        assertFalse(band.copy(startMs = -1.0).appliesTo(6000))
        assertFalse(band.copy(endMs = Double.NaN).appliesTo(6000))
    }

    @Test fun autoSeekPreservesTheControlsDeadlineUntilReadyOrUserInput() {
        val seek = SponsorSeek()
        assertFalse(seek.onState("ready"))
        seek.begin()
        assertTrue(seek.onState("buffering"))
        assertTrue(seek.active)
        assertTrue(seek.onState("ready"))
        assertFalse(seek.active)
        seek.begin()
        assertFalse(seek.onState("failed"))
        assertFalse(seek.active)
        seek.begin()
        seek.cancel()
        assertFalse(seek.onState("ready"))
    }
}
