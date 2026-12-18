package os.yaai.tv

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

// spec: docs/specs/tv-prefetch.spec.md#intents
class PrefetchTest {
    @Test
    fun aFocusedTabPrefetchesItselfThenItsRightNeighbour() {
        assertEquals(listOf(PrefetchRoute.LIBRARY, PrefetchRoute.VIDEOS), prefetchRoutes(focused = 3, current = 2))
    }

    @Test
    fun theTabOnScreenIsSkippedButItsNeighbourIsNot() {
        assertEquals(listOf(PrefetchRoute.LIBRARY), prefetchRoutes(focused = 2, current = 2))
        assertEquals(listOf(PrefetchRoute.HOME), prefetchRoutes(focused = 2, current = 3))
    }

    @Test
    fun deviceOnlyTabsPrefetchNothing() {
        assertEquals(listOf(PrefetchRoute.HOME), prefetchRoutes(focused = 1, current = 4))
        assertEquals(emptyList<PrefetchRoute>(), prefetchRoutes(focused = 7, current = 2))
        assertEquals(listOf(PrefetchRoute.LIVE), prefetchRoutes(focused = 5, current = 2))
    }

    // spec: docs/specs/tv-prefetch.spec.md#handover
    @Test
    fun aPrefetchIsJoinedOnlyByTheReadItServes() {
        val home = QueuedRead(Warm.FEED, 0)
        assertTrue(prefetchServes(home, QueuedRead(0, 0)))
        assertFalse(prefetchServes(home, QueuedRead(0, 1)))
        assertTrue(prefetchServes(QueuedRead(Warm.FEED, 2), QueuedRead(39, 0)))
        assertTrue(prefetchServes(QueuedRead(Warm.ROW, 4), QueuedRead(36, 4)))
        assertFalse(prefetchServes(QueuedRead(Warm.ROW, 4), QueuedRead(36, 5)))
        assertTrue(prefetchServes(QueuedRead(Warm.PAGE, 1), QueuedRead(5, 1)))
        assertTrue(prefetchServes(QueuedRead(Warm.BROADCASTS, 41), QueuedRead(41, 0)))
        assertFalse(prefetchServes(QueuedRead(Warm.BROADCASTS, 41), QueuedRead(42, 0)))
    }

    @Test
    fun aPreparedRecordingServesPlayOfTheSameVideoOnly() {
        val prepared = QueuedRead(Warm.RECORDING, 0, """["abc",[1,2]]""")
        assertTrue(prefetchServes(prepared, QueuedRead(28, 0, """["abc",[9,9],"key"]""")))
        assertFalse(prefetchServes(prepared, QueuedRead(28, 0, """["xyz",[9,9],"key"]""")))
        assertFalse(prefetchServes(prepared, QueuedRead(28, 0, "not json")))
    }

    @Test
    fun anUnrelatedActivationEndsARunningPrefetch() {
        val home = QueuedRead(Warm.FEED, 0)
        assertTrue(prefetchCurrent(home, emptyList()))
        assertTrue(prefetchCurrent(home, listOf(QueuedRead(Warm.BROADCASTS, 41))))
        assertTrue(prefetchCurrent(home, listOf(QueuedRead(0, 0))))
        assertFalse(prefetchCurrent(home, listOf(QueuedRead(0, 3))))
        assertFalse(prefetchCurrent(home, listOf(QueuedRead(2, 7))))
    }

    @Test
    fun aQueuedPrefetchNeverShieldsARunningOneFromAnActivation() {
        val live = QueuedRead(Warm.BROADCASTS, 41)
        val next = QueuedRead(Warm.BROADCASTS, 42)
        assertFalse(prefetchCurrent(live, listOf(next, QueuedRead(0, 0))))
        assertTrue(prefetchCurrent(live, listOf(next, QueuedRead(41, 0))))
        assertFalse(prefetchCurrent(next, listOf(QueuedRead(Warm.FEED, 1), QueuedRead(0, 0))))
    }

    @Test
    fun aHeldResultIsNotFetchedAgain() {
        var now = 0L
        val buffer = TakeOnce<String, Int>(1_000, clock = { now })
        assertFalse(buffer.holds("a"))
        buffer.put("a", 1)
        assertTrue(buffer.holds("a"))
        now = 1_001
        assertFalse(buffer.holds("a"))
    }

    @Test
    fun prefetchGenerationsStayAboveScreenRequests() {
        val tickets = PrefetchTickets()
        val first = tickets.next()
        assertTrue(first > 1L shl 40)
        assertEquals(first + 1, tickets.next())
    }

    @Test
    fun aShelfPageIsPrefetchedOnceUntilItIsShown() {
        val rows = OncePerPage<Int>()
        assertTrue(rows.first(3))
        assertFalse(rows.first(3))
        rows.shown(3)
        assertTrue(rows.first(3))
    }

    @Test
    fun aTakenResultIsGoneAndAnOldOneExpires() {
        var now = 0L
        val plans = TakeOnce<String, Int>(lifetimeMs = 100, limit = 2) { now }
        plans.put("a", 1)
        assertEquals(1, plans.take("a"))
        assertNull(plans.take("a"))
        plans.put("b", 2)
        now = 101
        assertNull(plans.take("b"))
    }

    @Test
    fun theOldestResultLeavesWhenTheBufferIsFull() {
        val plans = TakeOnce<String, Int>(lifetimeMs = 100, limit = 2) { 0L }
        plans.put("a", 1)
        plans.put("b", 2)
        plans.put("c", 3)
        assertNull(plans.take("a"))
        assertEquals(2, plans.take("b"))
        assertEquals(3, plans.take("c"))
    }
}
