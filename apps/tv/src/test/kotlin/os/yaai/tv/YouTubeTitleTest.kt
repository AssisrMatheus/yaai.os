package os.yaai.tv

import org.junit.Assert.assertEquals
import org.junit.Test

// screen: docs/screens/youtube-home.screen.md#behaviours
class YouTubeTitleTest {
    @Test fun normalizesOriginalAndSubmittedTitles() {
        assertEquals("Lost everything so we start again.", youtubeTitle("LOST EVERYTHING SO WE START AGAIN."))
        assertEquals("How I built a PC", youtubeTitle("How I Built A PC"))
        assertEquals("Using the Apple Vision Pro", youtubeTitle("Using the >Apple >Vision >Pro", submitted = true))
        assertEquals("How iOS works", youtubeTitle("HOW >iOS WORKS", submitted = true))
        assertEquals("YouTube on a PS5! Now in HD", youtubeTitle("YouTube ON A PS5! NOW IN HD"))
        assertEquals("A > B", youtubeTitle("A > B"))
    }

    @Test fun capitalizesContractionsAndRemovesClockAndStarEmoji() {
        assertEquals("It's finally here", youtubeTitle("⭐ IT'S FINALLY HERE ⏰"))
        assertEquals("It's finally here", youtubeTitle("it's finally here", submitted = true))
    }

    @Test fun stripsEmojiSequencesAndKeepsReadableFallbacks() {
        assertEquals("É isso aí", youtubeTitle("🔥 É ISSO 👨‍👩‍👧‍👦 AÍ 1️⃣"))
        assertEquals("Wi-Fi 7 router", youtubeTitle("Wi-Fi 7 ROUTER"))
        assertEquals("日本語", youtubeTitle("日本語 🎉"))
        assertEquals("🔥", youtubeTitle("🔥"))
    }

    @Test fun distinguishesTitleCaseFromEmphasisInHistory() {
        assertEquals("I did everything in Skyward Sword HD", youtubeTitle("I did EVERYTHING in Skyward Sword HD"))
        assertEquals("How I got Isaac's infinity%", youtubeTitle("How I Got Isaac's INFINITY%"))
        assertEquals("What 5g vs 10g vs 20g of creatine does to your body",
            youtubeTitle("What 5g vs 10g vs 20g of Creatine Does to Your Body"))
    }
}
