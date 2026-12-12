package os.yaai.tv

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

// screen: docs/screens/tv-home.screen.md#featured-artwork
class ThumbnailTest {
    @Test fun standardCardsMatchSmartTubeWithAndWithoutCollections() {
        assertEquals(200, artWidth(872, mediaColumns(5, false), 18))
        assertEquals(204, artWidth(666, mediaColumns(5, true), 18))
        assertEquals(2, mediaColumns(4, true))
        assertEquals(5, mediaColumns(6, false))
    }

    @Test fun coloredEdgeProtectsAuthoredFrame() {
        assertTrue(blackPadding(intArrayOf(0, 0x181818)))
        for (pixel in listOf(0x190000, 0x001900, 0x000019)) {
            assertFalse(blackPadding(intArrayOf(0, pixel, 0)))
        }
    }
}
