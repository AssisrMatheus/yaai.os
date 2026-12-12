package os.yaai.tv

import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

// screen: docs/screens/tv-home.screen.md#lifecycle
class PlaybackStartsTest {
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
}
