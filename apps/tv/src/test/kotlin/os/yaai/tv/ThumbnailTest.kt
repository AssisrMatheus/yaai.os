package os.yaai.tv

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

// screen: docs/screens/tv-home.screen.md#featured-artwork
class ThumbnailTest {
    // screen: docs/screens/youtube-home.screen.md#behaviours
    @Test fun onlyOptedInYoutubeRecordingsRequestMiddleFrames() {
        val video = "Ab9_-123456"
        assertEquals("https://i.ytimg.com/vi/$video/hq2.jpg", youtubeMiddleFrame(video, enabled = true, live = false))
        assertEquals(null, youtubeMiddleFrame(video, enabled = false, live = false))
        assertEquals(null, youtubeMiddleFrame(video, enabled = true, live = true))
        for (invalid in listOf("", "Ab9_-12345", "Ab9_-1234567", "../12345678", "Ab9?x=12345")) {
            assertEquals(null, youtubeMiddleFrame(invalid, enabled = true, live = false))
        }
    }

    @Test fun standardCardsMatchSmartTubeWithAndWithoutCollections() {
        assertEquals(200, artWidth(872, mediaColumns(5, false), 18))
        assertEquals(204, artWidth(666, mediaColumns(5, true), 18))
        assertEquals(2, mediaColumns(4, true))
        assertEquals(5, mediaColumns(6, false))
    }

    @Test fun coloredEdgeProtectsAuthoredFrame() {
        assertTrue(blackPadding(intArrayOf(0, 0x181818), 2, true))
        for (pixel in listOf(0x190000, 0x001900, 0x000019)) {
            assertFalse(blackPadding(intArrayOf(0, pixel, 0), 3, false))
        }
    }

    @Test fun tolerateCompressionOnlyAtTheInnerSeam() {
        val band = IntArray(120 * 11)
        band[0] = 0x704025
        assertTrue(blackPadding(band, 120, false))
        assertFalse(blackPadding(band, 120, true))
        band.reverse()
        assertTrue(blackPadding(band, 120, true))
        assertFalse(blackPadding(band, 120, false))
        band.fill(0x505050, band.size - 120)
        assertFalse(blackPadding(band, 120, true))
    }

    @Test fun libraryGeometryUsesMetadataBeforeImagesArrive() {
        val poster = LibraryArt.collection(listOf("title", "title"))
        assertEquals(5, poster.columns(3))
        assertEquals(180, poster.height(120))
        assertEquals(6, poster.columns(4))
        assertEquals(4, poster.columns(2))
        assertEquals(120, LibraryArt.collection(listOf("music")).height(120))
        assertEquals(90, LibraryArt.collection(listOf("other")).height(160))
        assertEquals(1, LibraryArt.collection(listOf("track")).columns(4))
        assertEquals(LibraryArt.STILL, LibraryArt.collection(emptyList()))
        assertEquals(LibraryArt.STILL, LibraryArt.collection(listOf("title", "other")))
    }

    @Test fun homePrefersStillOverPortraitAlbumAndLegacyContainer() {
        assertFalse(wideStill(400, 600))
        assertFalse(wideStill(500, 500))
        assertFalse(wideStill(480, 360))
        assertTrue(wideStill(1920, 1080))
    }
}
