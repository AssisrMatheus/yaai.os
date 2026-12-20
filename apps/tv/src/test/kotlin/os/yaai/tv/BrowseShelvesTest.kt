package os.yaai.tv

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

// screen: docs/screens/tv-home.screen.md#library
class BrowseShelvesTest {
    private val first = Any()
    private val second = Any()

    // screen: docs/screens/youtube-home.screen.md#tv-collections
    @Test fun videosHomeIncludesWatchLaterIndependentlyOfMainHome() {
        val arrival = listOf("yt:0", "later", "yt:1")
        assertEquals(arrival, arrival.sortedBy { shelfFamily(it, videos = true) })
        assertEquals("later", arrival.sortedBy { shelfFamily(it) }.last())
        for (visible in listOf(true, false)) {
            assertEquals(visible, showWatchLaterShelf(0, 0, visible))
            assertTrue(showWatchLaterShelf(1, 0, visible))
            for (section in youtubeSections.indices.drop(1)) {
                assertFalse(showWatchLaterShelf(1, section, visible))
            }
        }
    }

    // screen: docs/screens/youtube-home.screen.md#tv-collections
    @Test fun runningTimeShelvesFollowWatchLaterOnVideosHomeOnly() {
        assertEquals(listOf("short", "medium", "long"), lengthShelves.keys.toList())
        for (visible in listOf(true, false)) {
            assertEquals(39, contextReadAfter(0, 1, 0, visible))
            // A Watch later row that failed or came back empty still leads to the running time shelves.
            assertEquals(56, contextReadAfter(39, 1, 0, visible))
            assertEquals(if (visible) 39 else null, contextReadAfter(0, 0, 0, visible))
            assertNull(contextReadAfter(39, 0, 0, visible))
            for (kind in listOf(5, 36, 40, 56)) assertNull(contextReadAfter(kind, 1, 0, visible))
            for (section in youtubeSections.indices.drop(1)) {
                for (kind in listOf(0, 39)) assertNull(contextReadAfter(kind, 1, section, visible))
            }
        }
        // Without a saved order they keep arrival order among the provider shelves.
        val arrival = listOf("yt:0", "later", "length:short", "length:medium", "length:long", "yt:1")
        assertEquals(arrival, arrival.sortedBy { shelfFamily(it, videos = true) })
    }

    // screen: docs/screens/tv-home.screen.md#for-you
    @Test fun videoContinuationsNeverMountMoreThanOneRowPerFrame() {
        for (columns in 3..6) {
            for (count in listOf(0, 1, columns, columns + 1, 150)) {
                val indices = mutableListOf<Int>()
                while (indices.size < count) {
                    val frame = videoFrame(indices.size, count, columns)
                    assertTrue(frame.count() in 1..columns)
                    indices.addAll(frame)
                }
                assertEquals((0 until count).toList(), indices)
                assertTrue(videoFrame(count, count, columns).isEmpty())
            }
        }
    }

    @Test fun onlyTravelToAnotherRowReplaysTheSettle() {
        assertTrue(replaysSettle(RowAnchor(first, 5), RowAnchor(second, 5), previousAttached = true))
        // Left and Right stay in the row, so its leading card is unchanged.
        assertFalse(replaysSettle(RowAnchor(first, 5), RowAnchor(first, 5), previousAttached = true))
    }

    @Test fun entryReplacementAndColumnChangesSnap() {
        assertFalse(replaysSettle(null, RowAnchor(first, 5), previousAttached = false))
        assertFalse(replaysSettle(RowAnchor(first, 5), RowAnchor(second, 5), previousAttached = false))
        assertFalse(replaysSettle(RowAnchor(first, 5), RowAnchor(second, 6), previousAttached = true))
    }

    @Test fun bothVisibleEdgesKeepArtworkDuringHorizontalTravel() {
        assertTrue(shelfWindow(0, 3, 4, 15).containsAllCards(0..4))
        assertTrue(shelfWindow(0, 4, 4, 15).containsAllCards(0..5))
        assertTrue(shelfWindow(6, 6, 4, 15).containsAllCards(6..10))
        assertTrue(shelfWindow(10, 14, 4, 15).containsAllCards(11..14))
        assertEquals(0..1, shelfWindow(0, 1, 4, 2))
    }

    private fun IntRange.containsAllCards(cards: IntRange) = cards.all { it in this }

    @Test fun remountKeepsBothPreviewsUntilTheNewStripIsMeasured() {
        val pending = shelfWindow(null, 5, 4, 15)
        assertTrue(pending.containsAllCards(1..6))
        assertTrue(pending.containsAllCards(4..9))
        assertEquals(0..1, shelfWindow(null, 1, 4, 2))
    }

    @Test fun onlyFullColumnsCountWhenCrossingEitherPreview() {
        assertEquals(0, shelfOffset(0, 3, 4, 300))
        assertEquals(300, shelfOffset(0, 4, 4, 300))
        assertEquals(300, shelfOffset(600, 1, 4, 300))
        assertEquals(0, shelfOffset(300, 0, 4, 300))
        assertEquals(520, shelfOffset(0, 4, 3, 260))
    }

    @Test fun focusedRowMeetsTheViewportTop() {
        // No allowance for the preceding row's title and year.
        assertEquals(492, rowTop(500, 8))
        assertEquals(0, rowTop(4, 8))
    }

    // screen: docs/screens/tv-home.screen.md#for-you
    @Test fun unsavedShelvesTakeOneOrderWhicheverSourceAnswersFirst() {
        val expected = listOf("library:resume", "streams:history", "library:recent", "library:for_you", "yt:0", "later", "tv:News")
        fun arrange(arrival: List<String>, saved: List<String>) = arrival.sortedBy { saved.rank(it, shelfFamily(it)) }
        assertEquals(expected, arrange(expected.reversed(), emptyList()))
        assertEquals(expected, arrange(listOf("tv:News", "yt:0", "library:resume", "later", "library:for_you", "library:recent", "streams:history"), emptyList()))
    }

    @Test fun savedShelvesLeadAndTheRestKeepTheDefaultOrder() {
        val saved = listOf("tv:News", "later")
        val arrival = listOf("yt:0", "library:resume", "later", "tv:News", "yt:1")
        assertEquals(listOf("tv:News", "later", "library:resume", "yt:0", "yt:1"), arrival.sortedBy { saved.rank(it, shelfFamily(it)) })
    }

    @Test fun aNewShelfMountsAfterItsEqualsAndBeforeLaterFamilies() {
        assertEquals(0, shelfSlot(emptyList(), 4))
        assertEquals(2, shelfSlot(listOf(0, 4, 6), 4))
        assertEquals(0, shelfSlot(listOf(4, 6), 0))
        assertEquals(3, shelfSlot(listOf(0, 4, 6), 6))
    }

    // screen: docs/screens/tv-home.screen.md#preferences
    private fun stored(vararg rows: Pair<String, Boolean>) = rows.map { HomeCategory(it.first, it.first, it.second) }

    @Test fun settingsEditsSectionsAtTheirStoredPositions() {
        val entries = homeEntries(stored("resume" to true, "youtube" to true, "subscriptions" to true, "plex:a" to false,
            "later" to true, "recent" to false, "music" to true, "watched" to true))
        assertEquals(listOf(0, 1, 3, 4, 5), entries.map { it.index })
        assertEquals(listOf(true, true, false, true, false), entries.map { it.value.visible })
    }

    @Test fun watchLaterIsHiddenWhileYouTubeIs() {
        val entries = homeEntries(stored("resume" to true, "youtube" to false, "later" to true, "recent" to true))
        assertEquals(listOf("resume" to true, "youtube" to false, "later" to false, "recent" to true),
            entries.map { it.value.key to it.value.visible })
    }

    @Test fun aProfileSavedWithEveryFeedHiddenShowsAllSections() {
        val entries = homeEntries(stored("resume" to false, "youtube" to false, "subscriptions" to true, "later" to false, "recent" to false))
        assertTrue(entries.all { it.value.visible })
    }
}
