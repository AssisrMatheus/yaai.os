package os.yaai.tv

import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Test

// screen: docs/screens/tv-show.screen.md#navigation
class CatalogLocationTest {
    @Test fun goToShowUsesTheSeriesHeadingAndReturnsToTheSelectedEpisode() {
        val show = CatalogLocation("Anime").child("a", "Series", "", 3, true, null)
        val season = show.child("b", "Season 2", "", 1, false, null)
        val jump = season.child("c", "Series", "", 7, true, null)
        assertEquals("Series", season.series)
        assertNull(jump.series)
        assertEquals("Series", jump.title)
        assertEquals(7, jump.parent?.focus)
        assertEquals("Season 2", jump.parent?.title)
        assertEquals(1, jump.parent?.parent?.focus)
        assertEquals(3, jump.parent?.parent?.parent?.focus)
    }

    @Test fun browsingSeasonsPreservesTheOriginalSearchOnTheRootOnly() {
        val caller = ShowCaller("drama", null, "Series", "2026", null)
        val series = CatalogLocation(path = "a", title = "Series", caller = caller)
        val season = series.child("b", "Season 1", "", 0, false, null)
        assertNull(season.caller)
        assertEquals(caller, season.parent?.caller)
    }
}
