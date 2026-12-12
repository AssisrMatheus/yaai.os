package os.yaai.tv

import org.junit.Assert.assertEquals
import org.junit.Assert.assertNotEquals
import org.junit.Test

// spec: docs/specs/android-video.spec.md#disk-read-ahead
class RecordingCacheTest {
    @Test fun retainedSlotRequiresSameViewerProviderGrantAndRecording() {
        fun slot(viewer: Long = 1, provider: String = "plex", item: String = "a", grant: String = "1") =
            RecordingCache(viewer, provider, item, mapOf("auth" to grant)).folder
        assertEquals(slot(), slot())
        assertNotEquals(slot(), slot(viewer = 2))
        assertNotEquals(slot(), slot(provider = "youtube"))
        assertNotEquals(slot(), slot(item = "b"))
        assertNotEquals(slot(), slot(grant = "2"))
    }

    @Test fun renewingSessionKeepsSegmentsButChangingTracksDoesNot() {
        val slot = RecordingCache(1, "jellyfin", "a", emptyMap())
        val segment = "https://example.org/1.ts?PlaySessionId=one&AudioStreamIndex=1"
        assertEquals(slot.resource(segment), slot.resource(segment.replace("one", "two")))
        assertNotEquals(slot.resource(segment), slot.resource(segment.replace("Index=1", "Index=2")))
        assertNotEquals(slot.resource(segment), slot.resource(segment.replace("1.ts", "2.ts")))
    }

    @Test fun rotatedDirectLinksRequireTheSameVersionAndFormat() {
        val slot = RecordingCache(1, "youtube", "a", emptyMap())
        val url = "https://a.googlevideo.com/videoplayback?itag=2&clen=123&lmt=45&expire=1"
        assertEquals(slot.resource(url), slot.resource(url.replace("expire=1", "expire=3")))
        for (key in listOf("itag", "clen", "lmt")) {
            assertNotEquals(slot.resource(url), slot.resource(url.replace("$key=", "$key=7")))
        }
        val unknown = url.substringBefore("&lmt")
        assertNotEquals(slot.resource(unknown), slot.resource("$unknown&expire=3"))
    }
}
