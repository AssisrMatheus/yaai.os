package os.yaai.tv

import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

// screen: docs/screens/youtube-playback-controls.screen.md#android-tv
class SponsorBandTest {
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
}
