package os.yaai.tv

import java.util.Locale
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Test

// spec: docs/specs/android-video.spec.md#styled-dialogue
class SubtitlePreferencesTest {
    @Test fun chooseManualEnglishOverAutomaticAndUnrelatedFirstTracks() {
        val tracks = listOf(SubtitleLanguage("ar"), SubtitleLanguage("en-US", true), SubtitleLanguage("en-GB"))
        assertEquals(2, preferredSubtitle(tracks, "", Locale.US))
        assertEquals(0, preferredSubtitle(tracks, "ar", Locale.US))
        assertNull(preferredSubtitle(tracks, "pt", Locale.JAPAN))
    }

    @Test fun preferRequestedLanguageThenDeviceThenUnspecified() {
        val tracks = listOf(SubtitleLanguage("und"), SubtitleLanguage("eng"), SubtitleLanguage("pt_BR"))
        assertEquals(2, preferredSubtitle(tracks, "pt", Locale.US))
        assertEquals(1, preferredSubtitle(tracks, "de", Locale.US))
        assertEquals(0, preferredSubtitle(tracks, "", Locale.JAPAN))
        assertNull(preferredSubtitle(emptyList(), "en", Locale.UK))
    }
}
