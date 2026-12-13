package os.yaai.tv

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

// spec: docs/specs/twitch-chat.spec.md#transport
class TwitchChatTest {
    private val line = "@display-name=Reader;id=m-12;emotes=25:2-6,8-12 :viewer!x PRIVMSG #live :💜 Kappa Kappa!"

    @Test fun parsesNativeEmojiAfterSupplementaryCharactersWithoutLosingText() {
        val message = requireNotNull(twitchMessage(line, "live"))
        assertEquals("Reader", message.author)
        assertEquals("m-12", message.id)
        assertEquals("💜 Kappa Kappa!", message.runs.joinToString("") { it.text })
        assertEquals(listOf("Kappa", "Kappa"), message.runs.filter { it.image != null }.map { it.text })
        assertTrue(allowedChatImage(requireNotNull(message.runs[1].image), true, true))
    }

    @Test fun onlyTheSelectedChannelCanSupplyMessages() {
        assertNull(twitchMessage(line, "other"))
        assertNull(twitchMessage(line, "live\r\nJOIN #other"))
        assertNull(twitchMessage(line.replace("PRIVMSG", "NOTICE"), "live"))
        assertNull(twitchMessage(line.replace("id=m-12", "id="), "live"))
        assertNull(twitchMessage(line + "a".repeat(1025), "live"))
        assertEquals("viewer", twitchMessage(line.replace("Reader", ""), "live")?.author)
    }

    @Test fun malformedEmoteRangesAndPathsRemainReadable() {
        for (value in listOf("25:999-1000", "25:8-1", "../bad:2-6", "25:0-2147483647", "25:1")) {
            val row = requireNotNull(twitchMessage(line.replace("25:2-6,8-12", value), "live"))
            assertEquals(listOf(TwitchRun("💜 Kappa Kappa!")), row.runs)
        }
    }

    @Test fun aBurstOnlyRetainsTheLatestHundredAndDeliveryDoesNotRepeat() {
        val inbox = TwitchInbox<Int>()
        repeat(4096) { inbox.add(it) }
        val first = inbox.drain()
        inbox.add(4096)
        assertEquals((3996..4095).toList(), first)
        assertEquals(listOf(4096), inbox.drain())
        assertTrue(inbox.drain().isEmpty())
    }

    // spec: docs/specs/twitch-chat.spec.md#emotes
    @Test fun nativeImagesAreRestrictedBySourceAndPath() {
        val url = "https://static-cdn.jtvnw.net/emoticons/v2/emotesv2_abc/static/dark/2.0"
        assertTrue(allowedChatImage(url, true, true))
        assertFalse(allowedChatImage(url, true))
        assertFalse(allowedChatImage(url, false, true))
        assertFalse(allowedChatImage(url.replace(".net/", ".net.example/"), true, true))
        assertFalse(allowedChatImage(url.replace("emotesv2_abc", "../evil"), true, true))
        assertFalse(allowedChatImage("https://yt3.ggpht.com/icon", true, true))
    }

    @Test fun betterTtvOnlyReceivesCanonicalPublicIds() {
        assertEquals("https://api.betterttv.net/3/cached/users/twitch/123", channelCatalogue("123"))
        for (id in listOf(null, "", "0", "viewer", "123/other", "123?secret", "9".repeat(21))) {
            assertNull(channelCatalogue(id))
        }
        val id = "1234567890abcdef12345678"
        assertTrue(betterTtvCode("Cat", id))
        assertFalse(betterTtvCode("", id))
        assertFalse(betterTtvCode("two words", id))
        assertFalse(betterTtvCode("Cat", "../bad"))
    }
}
