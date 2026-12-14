package os.yaai.tv

import org.junit.Assert.*
import org.junit.Test

// screen: docs/screens/tv-settings.screen.md#behaviours
class TvUpdateTest {
    @Test fun distinguishesCurrentFromAccessAndTransportFailures() {
        assertEquals(UpdateResult.CURRENT, updateResult(1002, 1002))
        assertEquals(UpdateResult.CURRENT, updateResult(1001, 1002))
        assertEquals(UpdateResult.AVAILABLE, updateResult(1003, 1002))
        assertEquals(UpdateResult.ACCESS, updateResult(-1, 1002))
        assertEquals(UpdateResult.FAILED, updateResult(0, 1002))
    }

    @Test fun onlyTheFragmentHoldsTheSessionKey() {
        val key = "abcdef01".repeat(8)
        val offer = PairingOffer.updates("192.168.1.2:8766", key)
        assertEquals("http://192.168.1.2:8766/", offer.link.substringBefore('#'))
        assertEquals(key, offer.link.substringAfter('#'))
        assertEquals("ABCDEF", offer.code)
    }
}
