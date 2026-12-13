package os.yaai.tv

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

// screen: docs/screens/youtube-playback-controls.screen.md#android-tv
class ChatEmotesTest {
    @Test fun standardEmojiOnlyUseTheVersionedLiveChatDirectory() {
        val base = "https://www.youtube.com/s/gaming/emoji/828cb648/"
        val heart = base + "emoji_u2764.png"
        assertTrue(allowedChatImage(heart, liveEmoji = true))
        assertFalse(allowedChatImage(heart))
        assertTrue(allowedChatImage(base + "emoji_u1f469_200d_1f4bb.png", liveEmoji = true))
        for (url in listOf(heart + "?query", base + "../emoji_u2764.png", base + "emoji_u2764.svg",
            "https://www.youtube.com/watch", heart.replace(".com/", ".com.example/"))) {
            assertFalse(url, allowedChatImage(url, liveEmoji = true))
        }
    }

    @Test fun acceptsOnlyPublicYouTubeImageOrigins() {
        assertTrue(allowedChatImage("https://yt3.ggpht.com/icon=w48"))
        assertTrue(allowedChatImage("https://yt3.googleusercontent.com/member"))
        for (url in listOf("http://yt3.ggpht.com/a", "https://yt3.ggpht.com.other/a",
            "https://yt3.ggpht.com@other/a", "https://other@yt3.ggpht.com/a",
            "https://yt3.ggpht.com:8443/a", "https://yt3.ggpht.com", "bad url")) {
            assertFalse(url, allowedChatImage(url))
        }
    }

    @Test fun inlineGlyphsPreserveAspectRatioEvenWhenWidthIsCapped() {
        assertEquals(35 to 35, emoteBounds(84, 84, 35))
        assertEquals(20 to 40, emoteBounds(32, 64, 40))
        assertEquals(120 to 15, emoteBounds(256, 32, 40))
    }
}
