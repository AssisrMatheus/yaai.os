package os.yaai.tv

import org.junit.Assert.assertEquals
import org.junit.Test

// screen: docs/screens/tv-search.screen.md#states
class SearchPageTest {
    @Test fun identifyOnlyFailedServices() {
        assertEquals(listOf(R.string.plex), failedServices(listOf("failed", "ready"), "offline"))
        assertEquals(listOf(R.string.jellyfin, R.string.youtube), failedServices(listOf("ready", "failed"), "failed"))
        assertEquals(listOf(R.string.youtube), failedServices(emptyList(), "failed"))
        assertEquals(emptyList<Int>(), failedServices(listOf("offline", "pending"), "disabled"))
        assertEquals(emptyList<Int>(), failedServices(listOf("failed"), "ready"))
    }
}
