package os.yaai.tv

import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Test

// screen: docs/screens/tv-search.screen.md#behaviours
class SourceTracksTest {
    @Test fun labelsDoNotRepeatLanguageAndCodec() {
        assertEquals("Japanese  Stereo\n2.0ch Opus @ 128 kbps",
            trackDescription("Japanese", "Japanese / 2.0ch Opus @ 128 kbps", "Opus", "Stereo", "  "))
        assertEquals("English\nEnglishman", trackDescription("English", "Englishman", null, null, "  "))
        assertEquals("Commentary", trackDescription(null, "Commentary", null, null, "  "))
    }

    @Test fun externalFilesFollowLanguageAndRoleAcrossProviders() {
        val english = fileIdentity("eng", "English SDH")
        val hearing = fileIdentity("en", "English - Hearing Impaired - SUBRIP - External")
        val plain = fileIdentity("en", "English")
        assertNull(plain.match(listOf(fileIdentity("en", "English", forced = true))))
        assertEquals(0, english.match(listOf(fileIdentity("en", "English", hearing = true))))
        assertEquals(2, english.match(listOf(plain, fileIdentity("fr", "French SDH"), hearing)))
        assertEquals(0, hearing.match(listOf(english)))
        assertNull(english.match(listOf(hearing, hearing)))
        assertNull(plain.match(listOf(hearing, fileIdentity("en", "Forced"), fileIdentity("en", "Commentary"))))
        assertNull(plain.match(listOf(fileIdentity("en-GB", "English"))))
        assertNull(fileIdentity("und", "Unknown").match(listOf(fileIdentity("und", "Unknown"))))
    }

    @Test fun restoreByLanguageAndRoleAfterSourceReordersTracks() {
        val english = TrackIdentity("en", 0, "English")
        val commentary = english.copy(role = 8)
        assertEquals(2, english.match(listOf(commentary, english.copy(language = "de"), english.copy(label = null))))
        assertNull(english.match(listOf(commentary)))
        assertNull(english.match(emptyList()))
    }

    @Test fun refuseAmbiguousOrUnidentifiedTracks() {
        val main = TrackIdentity("en", 0, "Original")
        val other = main.copy(label = "Alternative")
        assertEquals(1, main.match(listOf(other, main)))
        assertNull(main.match(listOf(main, main)))
        assertNull(main.copy(label = null).match(listOf(main, other)))
        for (language in listOf(null, "", "und")) {
            val unknown = main.copy(language = language)
            assertNull(unknown.match(listOf(unknown)))
        }
    }
}
