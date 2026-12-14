package os.yaai.tv

import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Test

// screen: docs/screens/tv-show.screen.md#navigation
class CatalogLocationTest {
    // screen: docs/screens/tv-show.screen.md#behaviours
    @Test fun shufflePlaysEveryMatchedRowOnceAndPreviousRetracesTheSameOrder() {
        val playable = listOf(1, 3, 4, 8, 12)
        val start = requireNotNull(CatalogShuffle.start(42, playable, kotlin.random.Random(7)))
        val run = generateSequence(start) { it.step(true) }.take(playable.size + 1).toList()
        assertEquals(playable, run.map { it.row }.sorted())
        org.junit.Assert.assertNotEquals(playable, run.map { it.row })
        assertNull(start.step(false))
        run.zipWithNext().forEach { (current, next) ->
            assertEquals(42L, next.ticket)
            assertEquals(CompletionAction.NEXT, directCompletion(current.steps, false, false))
            assertEquals(current.row, next.step(false)?.row)
        }
        assertEquals(CompletionAction.CLOSE, directCompletion(run.last().steps, false, false))
    }

    @Test fun emptyAndSingleTitleShufflesHaveNoSuccessor() {
        assertNull(CatalogShuffle.start(1, emptyList()))
        val only = requireNotNull(CatalogShuffle.start(1, listOf(8)))
        assertEquals(8, only.row)
        assertEquals(DirectSteps(), only.steps)
    }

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
