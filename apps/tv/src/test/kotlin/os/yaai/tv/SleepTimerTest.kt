package os.yaai.tv

import org.junit.Assert.*
import org.junit.Test

// screen: docs/screens/tv-settings.screen.md#device-controls
class SleepTimerTest {
    @Test fun playersSleepOnlyAfterSetupAndOffNeverNeedsPermission() {
        for (display in listOf("SHIELD", "Android TV")) {
            assertEquals(TimerChange.OFF, timerChange(0, display, false))
            assertEquals(TimerChange.NEEDS_SETUP, timerChange(1, display, false))
            assertEquals(TimerChange.SLEEP, timerChange(10, display, true))
        }
    }

    @Test fun projectorStillShutsDownRegardlessOfAccessibility() {
        for (connected in listOf(false, true)) {
            assertEquals(TimerChange.SHUTDOWN, timerChange(1, "Projector_20261201.110743", connected))
            assertEquals(TimerChange.OFF, timerChange(0, "Projector_20261201.110743", connected))
        }
    }

    @Test fun projectorOwnsTheCountdownAndOffCancelsIt() {
        val firmware = "Projector_20261201.110743"
        for (hour in 1..10) {
            assertEquals(hour * 3600, projectorTimerSeconds(firmware, hour))
        }
        assertEquals(-1, projectorTimerSeconds(firmware, 0))
        assertNull(projectorTimerSeconds("Projector_20261201.110744", 1))
        assertNull(projectorTimerSeconds("SHIELD", 0))
    }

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
