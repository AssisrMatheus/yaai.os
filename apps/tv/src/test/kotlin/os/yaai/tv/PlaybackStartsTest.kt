package os.yaai.tv

import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

// screen: docs/screens/tv-home.screen.md#lifecycle
class PlaybackStartsTest {
    // screen: docs/screens/tv-queue.screen.md#events
    @Test fun completionWaitsForEditsAndNeverAdvancesAReplacement() {
        val event = QueueCompletion()
        event.record(7, "ended")
        assertTrue(event.take(7, "ended", true) == null)
        assertTrue(event.take(7, "ended", false) == "next")
        assertTrue(event.take(7, "ended", false) == null)
        event.record(8, "failed")
        assertTrue(event.take(9, "failed", false) == null)
        assertTrue(event.take(8, "failed", false) == null)
        event.record(8, "failed")
        event.clear()
        assertTrue(event.take(8, "failed", false) == null)
        event.record(8, "failed")
        assertTrue(event.take(8, "failed", false) == "failed")
    }

    @Test fun translucentActivityRetiresPendingOpenEvenWithoutStop() {
        val starts = PlaybackStarts()
        starts.resume()
        val ticket = starts.generation
        assertTrue(starts.accepts(ticket))
        starts.pause()
        assertFalse(starts.accepts(ticket))
        assertFalse(starts.accepts(starts.generation))
        starts.resume()
        assertFalse(starts.accepts(ticket))
        assertTrue(starts.accepts(starts.generation))
    }

    // screen: docs/screens/tv-search.screen.md#behaviours
    @Test fun pauseAllowsFolderNavigationButNeverPlaybackOrASourceSwitch() {
        val starts = PlaybackStarts()
        starts.resume()
        val ticket = starts.generation
        starts.pause()
        assertTrue(starts.acceptsOpen(ticket, switching = false, folder = true))
        assertFalse(starts.acceptsOpen(ticket, switching = false, folder = false))
        starts.resume()
        assertTrue(starts.acceptsOpen(ticket, switching = false, folder = true))
        assertFalse(starts.acceptsOpen(ticket, switching = true, folder = true))
        assertFalse(starts.acceptsOpen(ticket, switching = true, folder = false))
        assertFalse(starts.acceptsOpen(ticket, switching = false, folder = false))
    }
}
