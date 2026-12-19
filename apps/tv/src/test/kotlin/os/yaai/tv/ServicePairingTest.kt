package os.yaai.tv

import org.junit.Assert.assertEquals
import org.junit.Test

// screen: docs/screens/service-pairing.screen.md
class ServicePairingTest {
    @Test fun jellyfinKeepsTheServerBasePathAndLeadingZeroes() {
        val offer = PairingOffer.library(false, "001234", "https://media.example/jellyfin/")
        assertEquals("https://media.example/jellyfin/web/#/quickconnect?code=001234", offer.link)
        assertEquals("https://media.example/jellyfin", offer.address)
    }

    @Test fun plexUsesTheManualLinkPage() {
        val offer = PairingOffer.library(true, "ABCD", "")
        assertEquals("https://plex.tv/link", offer.link)
        assertEquals("ABCD", offer.code)
    }

    @Test fun smartTubeHandoffPrefillsOnlyTheUserCode() {
        val offer = PairingOffer.youtube("ABC DEF GHI", "https://www.google.com/device")
        assertEquals("https://youtube.com/qr/activate/ABC-DEF-GHI", offer.link)
        assertEquals("yt.be/activate", offer.address)
        assertEquals("ABC DEF GHI", offer.code)
    }

    @Test fun youtubeOAuthFallbackUsesLanFragmentAndShortCode() {
        val key = "a1b2c3" + "0".repeat(58)
        val offer = PairingOffer.youtubeOAuth("192.168.1.9:8766", key)
        assertEquals("http://192.168.1.9:8766/#$key", offer.link)
        assertEquals("192.168.1.9:8766", offer.address)
        assertEquals("A1B2C3", offer.code)
    }
}
