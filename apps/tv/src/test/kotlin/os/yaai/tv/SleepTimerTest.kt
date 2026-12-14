package os.yaai.tv

import org.junit.Assert.*
import org.junit.Test

// screen: docs/screens/tv-settings.screen.md#device-controls
class SleepTimerTest {
    @Test fun eachWholeHourExpiresAtItsOwnDeadline() {
        for (hour in 1..10) {
            val end = sleepDeadline(hour, 500L)
            assertEquals(500L + hour * 3600000L, end)
            assertFalse(sleepDue(end, end, end - 1))
            assertTrue(sleepDue(end, end, end))
            assertFalse(sleepDue(end, end - 1, end))
            assertFalse(sleepDue(sleepDeadline(0, 500L), end, end))
        }
    }
    @Test(expected = IllegalArgumentException::class) fun rejectsElevenHours() {
        sleepDeadline(11, 0)
    }
}
