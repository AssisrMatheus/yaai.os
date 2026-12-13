package os.yaai.tv

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

// screen: docs/screens/tv-home.screen.md#library
class BrowseShelvesTest {
    private val first = Any()
    private val second = Any()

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
}
