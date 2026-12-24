package os.yaai.tv

import androidx.media3.common.MimeTypes
import okhttp3.HttpUrl.Companion.toHttpUrl
import okhttp3.OkHttpClient
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

/** Offline checks of the decisions used by the Android player host. */
@androidx.media3.common.util.UnstableApi
class VideoSurfaceTest {
    // spec: docs/specs/twitch.spec.md#playback
    @Test fun twitchDeliveryStaysOnSecureProviderHosts() {
        val master = "https://usher.ttvnw.net/api/channel/hls/sample.m3u8".toHttpUrl()
        val media = "https://video-edge.ttvnw.net/segment.ts".toHttpUrl()
        assertTrue(twitchTarget(master, master))
        assertTrue(twitchTarget(master, media))
        assertFalse(permitted(master, media))
        for (host in listOf("other.example", "ttvnw.net.example", "fake-ttvnw.net", "edge.ttvnw.net:8443", "user@edge.ttvnw.net")) {
            assertFalse(twitchTarget(master, "https://$host/segment.ts".toHttpUrl()))
        }
        assertFalse(twitchTarget(master, "http://edge.ttvnw.net/x".toHttpUrl()))
        assertFalse(twitchTarget(media, master))
    }

    // spec: docs/specs/android-video.spec.md#transport
    @Test fun lookupAndMediaFailuresExhaustTheSameStartupBudget() {
        val retries = RecordingRetries()
        assertEquals(250L, retries.nextDelay(0, signedRefusal = true))
        assertEquals(500L, retries.nextDelay(0, signedRefusal = true))
        assertFalse(retries.publicOnly)
        assertEquals(1125L, retries.nextDelay(125))
        assertTrue(retries.publicOnly)
        assertNull(retries.nextDelay(0))
        assertNull(retries.nextDelay(125))
        val fresh = RecordingRetries()
        assertEquals(250L, fresh.nextDelay(0))
        fresh.nextDelay(0)
        fresh.nextDelay(0, signedRefusal = true)
        assertFalse(fresh.publicOnly)
    }

    @Test fun refreshOnlyOneRefusedPublicRecordingBeforeReady() {
        val start = RecordingStartup(true)
        for (code in listOf(null, 401, 404, 429, 500)) assertFalse(start.refresh(code))
        assertTrue(RecordingStartup(true).refresh(410))
        assertTrue(start.refresh(403))
        assertFalse(start.refresh(403))
        assertFalse(RecordingStartup(false).refresh(403))
        val playing = RecordingStartup(true)
        playing.ready()
        assertFalse(playing.refresh(403))
    }

    @Test fun aFullResponseCannotCauseAnUnboundedSkip() {
        assertTrue(ignoredRange("bytes=1000000000-", 200))
        assertFalse(ignoredRange("bytes=1000000000-", 206))
        assertFalse(ignoredRange("bytes=1000000000-", 302))
        assertFalse(ignoredRange("bytes=0-1024", 200))
        assertFalse(ignoredRange(null, 200))
    }

    // screen: docs/screens/youtube-playback-controls.screen.md#android-tv
    @Test fun labelAudioWithoutRawCodecIds() {
        assertEquals("HE-AAC", audioName("mp4a.40.5", "audio/mp4a-latm"))
        assertEquals("AAC", audioName("mp4a.40.2", null))
        assertEquals("Dolby Digital Plus", audioName(null, "audio/eac3"))
        assertNull(audioName("unknown", null))
    }
    // spec: docs/specs/android-video.spec.md#transport
    @Test fun broadcastCodecsAndLimits() {
        val pair = "avc1.640028,mp4a.40.2"
        assertTrue(broadcastVariant(pair, 1920, 1080, 60f))
        assertTrue(broadcastVariant("avc1.4D4015, mp4a.40.5", 426, 240, -1f))
        assertFalse(broadcastVariant(pair, 3840, 2160, 30f))
        assertFalse(broadcastVariant(pair, 1280, 720, 120f))
        assertFalse(broadcastVariant("avc1.640028", 1280, 720, 30f))
        assertFalse(broadcastVariant(null, 1280, 720, 30f))
    }
    // spec: docs/specs/android-video.spec.md#transport
    @Test fun finiteWindowsRespectSeeksAndTheLastShortRead() {
        assertEquals(100L, recordingSize("bytes 0-31/100", 0, 32, null))
        assertEquals(100L, recordingSize("bytes 75-99/100", 75, 32, 100))
        assertNull(recordingSize("bytes 0-31/100", 32, 32, 100))
        assertNull(recordingSize("bytes 32-62/100", 32, 32, 100))
        assertNull(recordingSize("bytes 32-63/101", 32, 32, 100))
        assertNull(recordingSize("bytes 32-63/*", 32, 32, null))
        assertNull(recordingSize(null, 0, 32, null))
        assertNull(recordingSize("bytes 0-9999999/10000000", 0, 10000000, null))
    }

    // spec: docs/specs/android-video.spec.md#disk-read-ahead
    @Test fun useTheLargestWritableCacheWithoutAddingOverlappingBudgets() {
        val phone = java.io.File("internal")
        val card = java.io.File("card")
        val mib = 1024L * 1024
        val both = listOf(phone, card)
        assertEquals(listOf(card, phone), cacheCandidates(phone, both) { if (it == card) 60000 * mib else 1700 * mib })
        assertEquals(listOf(phone), cacheCandidates(phone, both) { if (it == card) 513 * mib else 1700 * mib })
        assertEquals(both, cacheCandidates(phone, both) { 1024 * mib })
        assertTrue(cacheCandidates(phone, both) { 0L }.isEmpty())
    }

    @Test fun slowLinksEarnNoBurstAndVideoKeepsPriority() {
        val mib = 1024L * 1024
        assertEquals(mib, backgroundRate(true, 2160, 20000))
        assertEquals(mib, backgroundRate(true, 1080, 3000))
        assertEquals(6 * mib, backgroundRate(true, 1080, 19999))
        assertEquals(12 * mib, backgroundRate(true, 1080, 20000))
        assertEquals(12 * mib, backgroundRate(false, 2160, 0))
        val pacer = ReadPacer()
        assertEquals(0L, pacer.delayMs(0, 8192, mib))
        assertEquals(250L, pacer.delayMs(0, mib / 4, mib))
        assertEquals(250L, pacer.delayMs(4_000_000_000L, mib / 2, mib))
    }

    // screen: docs/screens/tv-home.screen.md#featured-artwork
    @Test fun titleArtRequiresReadableInkAndTransparency() {
        assertFalse(readableLogo(IntArray(20)))
        assertFalse(readableLogo(IntArray(20) { -1 }))
        assertFalse(readableLogo(intArrayOf(0, 0xff000000.toInt(), 0xff112233.toInt())))
        assertTrue(readableLogo(intArrayOf(0, -1, -1, 0xff000000.toInt())))
    }

    // spec: docs/specs/tv-library.spec.md#browse
    @Test fun coversRequireTheVerifiedPlaybackOriginAndProviderPath() {
        val origin = "https://home.invalid/media/Audio/one/stream"
        val image = "https://home.invalid/media/Items/id/Images/Primary?tag=abc"
        val valid = sleeveRequest(origin, image, "Authorization", "test")
        val logo = image.replace("Primary", "Logo")
        assertEquals("abc", sleeveRequest(origin, logo, "Authorization", "test")?.url?.queryParameter("tag"))
        assertNull(sleeveRequest(origin, logo.replace("home.", "foreign."), "Authorization", "test"))
        assertNull(sleeveRequest(origin, logo.replace("Logo", "Logo/0"), "Authorization", "test"))
        val landscape = image.replace("Primary", "Backdrop/0")
        assertEquals("abc", sleeveRequest(origin, landscape, "Authorization", "test")?.url?.queryParameter("tag"))
        assertNull(sleeveRequest(origin, landscape.replace("home.", "foreign."), "Authorization", "test"))
        assertNull(sleeveRequest(origin, landscape.replace("Backdrop/0", "Backdrop/1"), "Authorization", "test"))
        val original = sleeveRequest(origin, landscape, "Authorization", "test", original = true)
        assertEquals("abc", original?.url?.queryParameter("tag"))
        assertNull(original?.url?.queryParameter("maxWidth"))
        assertNull(sleeveRequest(origin, landscape.replace("home.", "other."), "Authorization", "test", original = true))
        assertEquals("768", valid?.url?.queryParameter("maxWidth"))
        assertEquals("abc", valid?.url?.queryParameter("tag"))
        assertEquals("test", valid?.header("Authorization"))
        assertNull(sleeveRequest(origin, image.replace("home.", "other."), "Authorization", "test"))
        assertNull(sleeveRequest(origin, image.replace("https:", "http:"), "Authorization", "test"))
        assertNull(sleeveRequest(origin, image, "X-Plex-Token", "test"))
        assertNull(sleeveRequest(origin, image, "Host", "test"))
        assertNull(sleeveRequest(origin, image, "Authorization", "bad\nvalue"))
        assertNull(sleeveRequest(origin, origin, "Authorization", "test"))
        val plex = sleeveRequest(origin, "https://home.invalid/library/metadata/1/thumb/1", "X-Plex-Token", "test")
        assertEquals("test", plex?.header("X-Plex-Token"))
    }

    // spec: docs/specs/android-video.spec.md#lifetime-and-playback
    @Test fun sampleQueuesLeaveRoomForArtworkAndDecoding() {
        val mib = 1024 * 1024
        assertEquals(32 * mib, sampleTarget(128L * mib))
        assertEquals(48 * mib, sampleTarget(192L * mib, live = true))
        assertEquals(72 * mib, sampleTarget(192L * mib))
        assertEquals(72 * mib, sampleTarget(Long.MAX_VALUE))
        assertEquals(900_000, bufferWindow(false))
        assertEquals(50_000, bufferWindow(true))
    }

    // spec: docs/specs/android-video.spec.md#disk-read-ahead
    @Test fun onlyCompletedReadAheadCertifiesCoverage() {
        assertFalse(readAhead({ true }) { error("retired download started") })
        var retired = false
        assertFalse(readAhead({ retired }) { retired = true })
        assertTrue(readAhead {})
        assertFalse(readAhead { throw java.util.concurrent.CancellationException() })
        assertFalse(readAhead { throw java.io.IOException() })
        try {
            assertFalse(readAhead { throw InterruptedException() })
            assertTrue(Thread.currentThread().isInterrupted)
        } finally {
            Thread.interrupted()
        }
    }

    // spec: docs/specs/android-video.spec.md#transport
    @Test fun acceptsOriginalAndConvertedTextIncludingAdaptiveCodecSuffixes() {
        for (mime in listOf(MimeTypes.TEXT_VTT, MimeTypes.APPLICATION_TTML, MimeTypes.APPLICATION_SUBRIP)) {
            assertTrue(mime, textSubtitle(mime, null))
            assertTrue("converted $mime", textSubtitle(MimeTypes.APPLICATION_MEDIA3_CUES, mime))
        }
        assertTrue(textSubtitle(MimeTypes.APPLICATION_MEDIA3_CUES, "text/vtt wvtt"))
        assertTrue(textSubtitle(MimeTypes.APPLICATION_MEDIA3_CUES, "application/ttml+xml stpp.ttml.im1t"))
    }

    // INV-PLAYBACK-001
    // spec: docs/specs/android-video.spec.md#transport
    @Test fun rejectsImageAndUnknownOriginsBeforeAndAfterConversion() {
        val rejected = listOf(
            MimeTypes.APPLICATION_PGS, MimeTypes.APPLICATION_DVBSUBS, MimeTypes.APPLICATION_VOBSUB,
            MimeTypes.APPLICATION_MEDIA3_CUES, "text/vtt-fake", "", null,
        )
        for (mime in rejected) {
            assertFalse(textSubtitle(mime, null))
            assertFalse(textSubtitle(MimeTypes.APPLICATION_MEDIA3_CUES, mime))
        }
        assertFalse(textSubtitle(MimeTypes.APPLICATION_PGS, "text/vtt"))
        assertFalse(textSubtitle(MimeTypes.APPLICATION_MEDIA3_CUES, "image/png text/vtt"))
    }

    // spec: docs/specs/android-video.spec.md#transport
    @Test fun redirectsAndNestedRequestsStayWithinSource() {
        val video = "https://a.googlevideo.com/videoplayback".toHttpUrl()
        val server = "https://video.example.org:9443/video".toHttpUrl()
        assertTrue(permitted(video, "https://b.googlevideo.com/a".toHttpUrl()))
        assertFalse(permitted(video, "https://b.googlevideo.com/a".toHttpUrl(), authenticated = true))
        assertTrue(permitted(server, "https://video.example.org:9443/part".toHttpUrl(), authenticated = true))
        assertTrue(permitted(server, "https://video.example.org:9443/part".toHttpUrl()))
        for (query in listOf("x-PLEX-token", "X-Plex-%54oken", "Api_Key", "access_token")) {
            assertFalse(permitted(server, "https://video.example.org:9443/part?$query=refused".toHttpUrl(), authenticated = true))
        }
        assertFalse(permitted(server, video))
        assertFalse(permitted(server, "https://video.example.org/v".toHttpUrl()))
        for (url in listOf(
            "https://a.googlevideo.com.example.org/v", "https://notgooglevideo.com/v",
            "http://a.googlevideo.com/v", "https://name@a.googlevideo.com/v",
            "https://a.googlevideo.com:444/v", "https://a.googlevideo.com/v#fragment",
        )) {
            assertFalse(url, permitted(video, url.toHttpUrl()))
        }
    }

    // spec: docs/specs/android-video.spec.md#disk-read-ahead
    @Test fun reservesTheLargerOfHalfAGibibyteAndTenPercent() {
        assertEquals(536870912L, diskReserve(1L))
        assertEquals(536870912L, diskReserve(5368709120L))
        assertEquals(1000000000L, diskReserve(10000000000L))
    }

    // spec: docs/specs/android-video.spec.md#transport
    @Test fun defersUntilLayoutAndRefitsTheSameAnamorphicVideoAfterResize() {
        assertNull(fitVideo(0, 0, 720, 576, 16f / 15))
        assertNull(fitVideo(1920, 1080, 0, 0, 1f))
        assertNull(fitVideo(1920, 1080, 720, 576, Float.NaN))
        assertEquals(1440 to 1080, fitVideo(1920, 1080, 720, 576, 16f / 15))
        assertEquals(1080 to 810, fitVideo(1080, 1920, 720, 576, 16f / 15))
        assertEquals(1920 to 1080, fitVideo(1920, 1080, 3840, 2160, 1f))
    }

    // spec: docs/specs/android-video.spec.md#lifetime-and-playback
    @Test fun retirementCancelsOpenBodiesAndRejectsLateStartsWithoutAffectingReplacement() {
        val client = OkHttpClient()
        val request = okhttp3.Request.Builder().url("https://media.example/video").build()
        val old = PlaybackCalls()
        val next = PlaybackCalls()
        val completed = client.newCall(request)
        val reading = client.newCall(request)
        val replacement = client.newCall(request)
        old.callStart(completed)
        old.callEnd(completed)
        old.callStart(reading)
        next.callStart(replacement)
        old.cancel(retire = true)
        assertTrue(reading.isCanceled())
        assertFalse(completed.isCanceled())
        assertFalse(replacement.isCanceled())
        val late = client.newCall(request)
        old.callStart(late)
        assertTrue(late.isCanceled())
        next.cancel()
        assertTrue(replacement.isCanceled())
        val newTrack = client.newCall(request)
        next.callStart(newTrack)
        assertFalse(newTrack.isCanceled())
        next.callEnd(newTrack)
    }

    // spec: docs/specs/android-video.spec.md#lifetime-and-playback
    @Test fun retiringPlaybackShutsDownOnlyItsOwnHttpDispatcher() {
        val old = OkHttpClient()
        val transport = old.newBuilder().build()
        val replacement = OkHttpClient()
        try {
            old.closePlayback()
            assertTrue(transport.dispatcher.executorService.isShutdown)
            assertFalse(replacement.dispatcher.executorService.isShutdown)
        } finally {
            old.closePlayback()
            replacement.closePlayback()
        }
    }
}
