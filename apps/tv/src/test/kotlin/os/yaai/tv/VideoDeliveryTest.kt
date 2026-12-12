package os.yaai.tv

import androidx.media3.common.PlaybackException
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

// spec: docs/specs/android-video.spec.md#transport
class VideoDeliveryTest {
    @Test fun skipSilentRemuxWhenTransportStreamCannotCarryTheSelectedCodec() {
        assertFalse(transportStreamCompatible("video/hevc", "audio/opus"))
        assertFalse(transportStreamCompatible("video/av01", "audio/ac3"))
        assertTrue(transportStreamCompatible("video/avc", "audio/mp4a-latm"))
        assertTrue(transportStreamCompatible("video/hevc", "audio/eac3"))
    }

    @Test fun startupTriesEachFormatOnceAndOnlyForCompatibilityFailures() {
        val order = generateSequence(VideoDelivery.ORIGINAL) { it.recovery(true, false, false) }.take(5).toList()
        assertEquals(listOf(VideoDelivery.ORIGINAL, VideoDelivery.REPACK, VideoDelivery.AUDIO, VideoDelivery.VIDEO), order)
        assertTrue(incompatibleStream(PlaybackException.ERROR_CODE_DECODING_FORMAT_UNSUPPORTED))
        for (code in listOf(PlaybackException.ERROR_CODE_IO_BAD_HTTP_STATUS,
            PlaybackException.ERROR_CODE_IO_NETWORK_CONNECTION_FAILED,
            PlaybackException.ERROR_CODE_DRM_CONTENT_ERROR)) {
            assertFalse(incompatibleStream(code))
            assertNull(VideoDelivery.ORIGINAL.recovery(incompatibleStream(code), false, false))
        }
    }

    @Test fun failedManualSwitchRestoresOriginalOnceAndNeverRestartsAfterReady() {
        assertEquals(VideoDelivery.ORIGINAL, VideoDelivery.AUDIO.recovery(false, true, false))
        assertNull(VideoDelivery.ORIGINAL.recovery(true, true, false))
        for (manual in listOf(true, false)) assertNull(VideoDelivery.AUDIO.recovery(true, manual, true))
    }
}
