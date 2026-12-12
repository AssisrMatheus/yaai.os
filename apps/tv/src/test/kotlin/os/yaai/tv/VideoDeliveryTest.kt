package os.yaai.tv

import androidx.media3.common.PlaybackException
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

// spec: docs/specs/android-video.spec.md#transport
class VideoDeliveryTest {
    @Test fun replacementRecordingEndsTheAttemptEvenWithoutReady() {
        assertFalse(recordingDecision("buffering"))
        assertTrue(recordingDecision("ended"))
        assertTrue(recordingDecision("failed"))
        assertTrue(recordingDecision("ready"))
    }

    @Test fun alternateAudioRecoveryKeepsTheVersionPickerAndCannotLoop() {
        val files = DirectVersions(listOf("original", "alternate"))
        assertFalse(files.canChoose(VideoDelivery.AUDIO))
        assertTrue(files.begin(1))
        assertFalse(files.needsAudio(VideoDelivery.ORIGINAL, false, true))
        assertFalse(files.needsAudio(VideoDelivery.ORIGINAL, true, false))
        assertTrue(files.needsAudio(VideoDelivery.ORIGINAL, true, true))
        assertFalse(files.needsAudio(VideoDelivery.AUDIO, true, true))
        files.commit()
        assertTrue(files.canChoose(VideoDelivery.AUDIO))
        assertTrue(files.begin(0))
        assertFalse(files.needsAudio(VideoDelivery.ORIGINAL, true, true))
        assertTrue(files.rollback())
        assertTrue(files.needsAudio(VideoDelivery.ORIGINAL, true, true))
        assertFalse(files.rollback())
    }

    @Test fun endingBeforeReadinessDoesNotAdvanceTheQueue() {
        val files = DirectVersions(listOf("long", "short"))
        assertFalse(files.startupFailed("ended"))
        assertTrue(files.begin(1))
        assertFalse(files.startupFailed("buffering"))
        assertTrue(files.startupFailed("ended"))
        assertTrue(files.rollback())
        assertTrue(files.startupFailed("ended"))
        assertFalse(files.rollback())
        files.commit()
        assertFalse(files.startupFailed("ended"))
    }

    @Test fun directFilesCommitOnlyWhenReadyAndRevertOnce() {
        val files = DirectVersions(listOf("1080p", "2160p"))
        assertFalse(files.begin(0))
        assertFalse(files.begin(2))
        assertTrue(files.begin(1))
        assertFalse(files.begin(1))
        assertEquals(0, files.selected)
        files.commit()
        assertEquals(1, files.selected)
        assertFalse(files.rollback())
        assertTrue(files.begin(0))
        assertTrue(files.rollback())
        assertEquals(1, files.pending)
        assertFalse(files.rollback())
        files.commit()
        assertNull(files.pending)
        assertEquals(1, files.selected)
    }

    @Test fun recordingAudioAndQualityAreIndependent() {
        val heights = listOf(1080, 480)
        val current = RecordingSelection(1080)
        assertTrue(current.valid(heights, 0))
        val dubbed = current.copy(audio = 1)
        assertFalse(dubbed.valid(heights, 0))
        assertTrue(dubbed.valid(heights, 2))
        assertFalse(dubbed.copy(audio = -1).valid(heights, 2))
        assertFalse(dubbed.copy(height = 720).valid(heights, 2))
        assertEquals(1, dubbed.copy(height = 480).audio)
    }

    @Test fun serverRefusalRetiresOnlyAnIncompatibleRepack() {
        val option = RemuxAvailability()
        val mode = VideoDelivery.REPACK
        assertEquals(VideoDelivery.ORIGINAL, option.recover(mode, false, false, VideoDelivery.ORIGINAL))
        assertTrue(option.available(true))
        assertEquals(VideoDelivery.AUDIO, option.recover(mode, true, false, null))
        assertFalse(option.available(true))
    }

    @Test fun rollbackDoesNotOfferAFailedRepackAgain() {
        val option = RemuxAvailability()
        option.observe(true)
        assertTrue(option.available(null))
        assertEquals(VideoDelivery.ORIGINAL, option.recover(VideoDelivery.REPACK, true, false, VideoDelivery.ORIGINAL))
        assertFalse(option.available(true))
        option.observe(true)
        assertFalse(option.available(null))
        assertTrue(RemuxAvailability().available(true))
    }

    @Test fun onlyRecognizedStandaloneTextFilesReachAParser() {
        val subRip = "1\n00:00:01,000 --> 00:00:03,000\nHello".toByteArray()
        assertTrue(readTextBytes(subRip.inputStream(), subRip.size).contentEquals(subRip))
        assertTrue(readTextBytes(subRip.inputStream(), subRip.size - 1).isEmpty())
        assertTrue(readTextBytes((subRip + 0.toByte()).inputStream()).isEmpty())
        assertTrue(readVtt(subRip.inputStream()).isEmpty())
        for (format in listOf("ass", "srt", "ttml", "vtt")) assertTrue(fileMime(format) != null)
        for (format in listOf("pgs", "vobsub", "dvbsub", "unknown", "")) assertNull(fileMime(format))
    }

    @Test fun textRequiresABoundedWebVttFile() {
        val data = "\uFEFFWEBVTT\n\n00:00:00.000 --> 00:00:01.000\nYes".toByteArray()
        assertTrue(readVtt(data.inputStream(), data.size).contentEquals(data))
        assertTrue(readVtt(data.inputStream(), data.size - 1).isEmpty())
        for (invalid in listOf("", "WEBVTTbad", "WEBVTT\n\u0000", "<html>")) {
            assertTrue(readVtt(invalid.byteInputStream()).isEmpty())
        }
    }

    @Test fun subtitleOrdinalRequiresTheOriginalLanguageOrder() {
        val list = listOf("en", "en", "ja")
        assertEquals(1, matchTextOrdinal(1 to list, listOf("eng", "eng", "jpn")))
        assertNull(matchTextOrdinal(1 to list, listOf("en", "ja", "en")))
        assertNull(matchTextOrdinal(1 to list, listOf("en", "en")))
        assertNull(matchTextOrdinal(-1 to list, list))
        assertNull(matchTextOrdinal(0 to listOf(null), listOf(null)))
    }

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

    @Test fun failedReturnToIncompatibleOriginalRestoresAudioConversionOnce() {
        val working = VideoDelivery.AUDIO
        for (mode in listOf(VideoDelivery.ORIGINAL, VideoDelivery.REPACK, VideoDelivery.VIDEO)) {
            assertEquals(working, mode.recovery(true, true, false, working))
            assertEquals(working, mode.recovery(false, true, false, working))
        }
        assertNull(working.recovery(true, true, false, working))
        assertNull(working.recovery(false, true, false, working))
    }

    @Test fun failedManualSwitchRestoresOriginalOnceAndNeverRestartsAfterReady() {
        assertEquals(VideoDelivery.ORIGINAL, VideoDelivery.AUDIO.recovery(false, true, false))
        assertNull(VideoDelivery.ORIGINAL.recovery(true, true, false))
        for (manual in listOf(true, false)) assertNull(VideoDelivery.AUDIO.recovery(true, manual, true))
    }
}
