package os.yaai.tv

import android.app.Instrumentation
import android.content.Context

// spec: docs/specs/android-video.spec.md#device-dialogue-check
internal fun Instrumentation.checkScopes() {
    val fixture = "scopes-check-" + java.util.UUID.randomUUID()
    val show = "f".repeat(64)
    val films = "a".repeat(64)
    fun open(group: String?, viewer: Long = 1) = PlaybackPreferences(
        requireNotNull(playbackScope(viewer, group == null, group)),
        targetContext.getSharedPreferences(fixture, Context.MODE_PRIVATE))
    val english = TrackIdentity("en", 0, "English")
    val french = TrackIdentity("fr", 0, "French")
    try {
        open(show).apply {
            saveAudio(french)
            saveText(english)
            saveMode(VideoDelivery.AUDIO)
        }
        open(films).apply {
            saveText(null)
            saveFile(FileQuality("1080p · AVC", 1080))
        }
        open(null).apply {
            height = 720
            speed = 125
            saveRecordingAudio("French")
        }
        check(open(show).audio(listOf(english, french)) == 1)
        check(open(show).text(listOf(french, english)) == 1)
        check(open(show).mode() == VideoDelivery.AUDIO)
        check(open(show).height == null && !open(show).captionsOff)
        check(open(films).file(listOf(FileQuality("2160p · HEVC", 2160), FileQuality("1080p · HEVC", 1080))) == 1)
        check(open(films).captionsOff && open(films).audio(listOf(french)) == null)
        check(open(null).height == 720 && open(null).speed == 125)
        check(open(null).recordingAudio(listOf("English", "French")) == 1)
        check(open(null, 2).height == null && open(show, 2).mode() == null)
    } finally {
        targetContext.deleteSharedPreferences(fixture)
    }
}
