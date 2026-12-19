package os.yaai.tv

import org.junit.Assert.assertEquals
import org.junit.Test

// screen: docs/screens/tv-search.screen.md#states
class SearchPageTest {
    // screen: docs/screens/tv-home.screen.md#for-you
    @Test fun channelsCannotWinTheRaceAgainstThePreferredLibraryShelf() {
        val order = listOf("library:recent", "library:resume")
        assertEquals(false, homeReady(order, emptyList(), true, true))
        assertEquals(false, homeReady(order, listOf("resume"), true, false))
        assertEquals(true, homeReady(order, listOf("recent"), true, true))
        assertEquals(true, homeReady(emptyList(), listOf("resume"), true, true))
    }

    @Test fun emptyLibrariesLetVideosAnswerBeforeFallingBackToChannels() {
        assertEquals(false, homeReady(emptyList(), emptyList(), false, true))
        assertEquals(true, homeReady(emptyList(), emptyList(), false, false))
        assertEquals(true, homeReady(emptyList(), listOf("recent"), false, true))
    }

    // screen: docs/screens/tv-home.screen.md#for-you
    @Test fun firstLayoutIncludesTheFocusedRowAndNeverTruncatesAShortTail() {
        for (width in 3..6) {
            assertEquals(0, homeBatch(0, width, 0, -1))
            assertEquals(2 * width, homeBatch(40, width, 0, -1))
            assertEquals(2 * width, homeBatch(40, width, 2 * width, 0))
            assertEquals(4 * width, homeBatch(40, width, 2 * width, width))
            assertEquals(4 * width, homeBatch(40, width, 4 * width, width + 1))
            assertEquals(minOf(40, 7 * width), homeBatch(40, width, 0, 4 * width + 1))
            assertEquals(39, homeBatch(39, width, 0, 38))
            assertEquals(36, homeBatch(39, width, 36, 0))
        }
    }

    @Test fun identifyOnlyFailedServices() {
        assertEquals(listOf(R.string.plex), failedServices(listOf("failed", "ready"), "offline"))
        assertEquals(listOf(R.string.jellyfin, R.string.youtube), failedServices(listOf("ready", "failed"), "failed"))
        assertEquals(listOf(R.string.youtube), failedServices(emptyList(), "failed"))
        assertEquals(emptyList<Int>(), failedServices(listOf("offline", "pending"), "disabled"))
        assertEquals(emptyList<Int>(), failedServices(listOf("failed"), "ready"))
    }

    // screen: docs/screens/tv-home.screen.md#for-you
    @Test fun groupedHomeKeepsTheFirstPublishedShelfAndTitle() {
        val first = SearchChoice("jellyfin", 0)
        val merged = listOf(listOf(SearchChoice("plex", 0)), listOf(SearchChoice("plex", 1), first))
        assertEquals(listOf(1, 0, null, null), homeOrder(merged, 2, first, grouped = true))
        assertEquals(listOf(null, null, 0, 1), homeOrder(merged, 2, null, grouped = true, videoFirst = true))
        assertEquals(listOf(0, 1, null), homeOrder(merged, 1, null, grouped = true))
    }

    @Test fun firstPublishedTitleSurvivesLateSources() {
        val first = SearchChoice("jellyfin", 0)
        val merged = listOf(listOf(SearchChoice("plex", 0)), listOf(SearchChoice("plex", 1), first))
        assertEquals(listOf(1, null, 0, null, null), homeOrder(merged, 3, first))
        assertEquals(listOf(null, 0, null, 1), homeOrder(merged, 2, null))
        assertEquals(listOf(1, 0), homeOrder(merged, 0, first))
        assertEquals(listOf(null, null), homeOrder(emptyList(), 2, first))
        assertEquals(emptyList<Int?>(), homeOrder(emptyList(), 0, null))
    }

    // screen: docs/screens/tv-search.screen.md#states
    @Test fun pressSurvivesOnlyTheSameTitleInTheSameRequest() {
        val episode = SearchChoice("jellyfin", 0)
        val merged = listOf(SearchChoice("plex", 0), episode)
        assertEquals(true, continuesPress(5, 5, episode, merged))
        assertEquals(false, continuesPress(4, 5, episode, merged))
        assertEquals(false, continuesPress(5, 5, episode, merged.take(1)))
        assertEquals(false, continuesPress(5, 5, episode, null))
        assertEquals(false, continuesPress(5, 5, null, merged))
    }

    // screen: docs/screens/tv-home.screen.md#featured-artwork
    @Test fun artworkWindowTracksFocusAcrossPartialRowsAndScaleChanges() {
        assertEquals(0 until 0, nearbyRows(0, -1, 5))
        assertEquals(0 until 15, nearbyRows(100, -8, 5))
        assertEquals(0 until 4, nearbyRows(4, 2, 6))
        assertEquals(8 until 28, nearbyRows(400, 19, 4))
        assertEquals(12 until 25, nearbyRows(25, 24, 6))
    }
}
