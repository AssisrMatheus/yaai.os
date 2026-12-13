package os.yaai.tv

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

// spec: docs/specs/android-video.spec.md#remembered-playback-choices
class PlaybackPreferencesTest {
    private val store = mutableMapOf<String, String?>()
    private fun open(group: String? = null, viewer: Long = 1) =
        PlaybackPreferences(requireNotNull(playbackScope(viewer, group == null, group)), store::get, store::set)

    @Test fun viewerScopeAndProviderDoNotLeak() {
        val show = "a".repeat(64)
        val film = "b".repeat(64)
        open(show).saveText(null)
        open(show).speed = 125
        open().height = 720
        assertTrue(open(show).captionsOff)
        assertEquals(125, open(show).speed)
        assertFalse(open(film).captionsOff)
        assertNull(open(show, 2).speed)
        assertNull(open(film).height)
        assertNull(open(viewer = 2).height)
        assertEquals(720, open().height)
        open().height = null
        assertNull(open().height)
        assertNull(playbackScope(1, false, ""))
        assertNull(playbackScope(0, true, null))
    }

    @Test fun tracksFollowLanguagesAndRolesWithoutRetainingLabels() {
        val main = TrackIdentity("fr", 0, "Main")
        val other = main.copy(label = "Other")
        val foreign = main.copy(language = "en")
        open().saveAudio(main)
        open().saveText(foreign)
        assertEquals(1, open().audio(listOf(other, main)))
        assertEquals(1, open().audio(listOf(foreign, other)))
        assertNull(open().audio(listOf(other, other)))
        assertNull(open().text(listOf(foreign.copy(forced = true), foreign.copy(automatic = true))))
        assertEquals(1, open().text(listOf(main, foreign)))
        assertFalse(store.values.any { it?.contains("Main") == true })
        open().saveText(null)
        assertNull(open().text(listOf(foreign)))
        assertTrue(open().captionsOff)
    }

    @Test fun qualityAndAudioRequireUnambiguousAvailableChoices() {
        open().saveRecordingAudio("English")
        assertEquals(1, open().recordingAudio(listOf("French", "English")))
        assertNull(open().recordingAudio(listOf("English", "English")))
        assertNull(open().recordingAudio(listOf("French")))
        val hd = FileQuality("720p · AVC", 720)
        val full = FileQuality("1080p · AVC", 1080)
        val hevc = FileQuality("1080p · HEVC", 1080)
        open().saveFile(full)
        assertNull(open().file(listOf(hd)))
        assertEquals(1, open().file(listOf(hevc, full)))
        assertEquals(1, open().file(listOf(hd, hevc)))
        assertNull(open().file(listOf(full, full)))
        open().saveMode(VideoDelivery.AUDIO)
        assertNull(open().file(listOf(full)))
        assertEquals(VideoDelivery.AUDIO, open().mode())
    }
}
