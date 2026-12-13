package os.yaai.tv

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

// spec: docs/specs/twitch-chat.spec.md#transport
class TwitchChatTest {
    private val line = "@display-name=Reader;id=m-12;emotes=25:2-6,8-12 :viewer!x PRIVMSG #live :💜 Kappa Kappa!"

    // spec: docs/specs/twitch-chat.spec.md#badges
    @Test fun preservesRoleAndAccountBadgeOrderAndExactVersions() {
        fun badges(value: String) = requireNotNull(twitchMessage(
            line.replace("@", "@badge-info=subscriber/42;badges=$value;"), "live")).badges
        assertEquals(emptyList<String>(), badges(""))
        assertEquals(listOf("broadcaster/1", "subscriber/3012", "premium/1"),
            badges("broadcaster/1,subscriber/3012,premium/1,subscriber/3"))
        assertEquals(listOf("moderator/1", "vip/1"), badges("moderator/1,broken,../x,a/b/c,vip/1,empty/"))
        assertEquals(6, badges((1..100).joinToString(",") { "role-$it/1" }).size)
    }

    // spec: docs/specs/twitch-chat.spec.md#badges
    @Test fun acceptsOnlyBadgeArtworkFromTheVersionedTwitchDirectory() {
        val image = "https://static-cdn.jtvnw.net/badges/v1/5527c58c-fb7d-422d-b71b-f309dcb85cc1/2"
        assertEquals(TwitchBadge("Broadcaster", image), twitchBadge("broadcaster/1", "Broadcaster", image))
        for (invalid in listOf(image + "?token=1", image.replace(".net/", ".net.other/"),
            image.replace("https:", "http:"), image.replace("/v1/", "/../"), image.dropLast(1) + "9")) {
            assertNull(twitchBadge("broadcaster/1", "Broadcaster", invalid))
        }
        assertNull(twitchBadge("broadcaster/1", "", image))
        assertFalse(allowedChatImage(image, liveEmoji = true, twitch = true))
    }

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

    // spec: docs/specs/twitch-chat.spec.md#emotes
    @Test fun matchesChannelAndSharedEmotesOnlyInsideTheMessage() {
        val shared = mapOf("doctorDance" to "5824e0d754d3afb61d47f6b3", "forsenCoomer" to "5fa0b629710f8302f0c9d53c")
        val channel = mapOf("forsenCoomer" to "61fed4db06fd6a9f5be380bb")
        val global = mapOf("Clap" to "55b6f480e66682f576dd94f5", "doctorDance" to "other")
        val author = "doctorDance  "
        val text = author + "💜 forsenCoomer\u00a0doctorDance Clap doctorDance! clap " + "a".repeat(65) + "Clap"
        val hits = mutableListOf<Pair<String, String>>()
        betterTtvMatches(text, author.length, shared + channel, global) { from, end, id ->
            hits.add(text.substring(from, end) to betterTtvImage(id, 42))
        }
        assertEquals(listOf(
            "forsenCoomer" to "https://cdn.betterttv.net/emote/61fed4db06fd6a9f5be380bb/2x.png",
            "doctorDance" to "https://cdn.betterttv.net/emote/5824e0d754d3afb61d47f6b3/2x.png",
            "Clap" to "https://cdn.betterttv.net/emote/55b6f480e66682f576dd94f5/2x.png"
        ), hits)
    }

    @Test fun animatedOriginalsUseBoundedStaticFramesAtTheRequestedScale() {
        val base = "https://cdn.betterttv.net/emote/5824e0d754d3afb61d47f6b3/"
        for ((height, tier) in listOf(28 to 1, 29 to 2, 56 to 2, 57 to 3, 180 to 3)) {
            assertEquals(base + "${tier}x.png", betterTtvImage("5824e0d754d3afb61d47f6b3", height))
        }
    }

    // spec: docs/specs/twitch-chat.spec.md#emotes
    @Test fun youtubeSetsRequirePublicChannelIds() {
        val channel = "UCabcdefghijklmnopqrstuv"
        assertEquals("https://api.betterttv.net/3/cached/users/youtube/$channel", youtubeCatalogue(channel))
        assertNull(youtubeCatalogue("123"))
        assertNull(youtubeCatalogue("UCabcdefghijklmnopqrstu/"))
        assertNull(youtubeCatalogue(null))
    }

    @Test fun onlyRegisteredNamesMatchAndChannelSetsOverrideGlobals() {
        val code = requireNotNull(sevenEmote("catJAM", "01JAWQT6TSGWJFMHPNRWZ475YB", true))
        assertNull(sevenEmote("cat JAM", code.id, true))
        assertNull(sevenEmote("catJAM", "../" + code.id, true))
        assertEquals("https://cdn.7tv.app/emote/${code.id}/2x.webp", code.motion(2))
        assertEquals("https://cdn.7tv.app/emote/${code.id}/2x_static.webp", code.still(42))
        assertNull(code.copy(animated = false).motion(1))
        val hits = mutableListOf<String>()
        betterTtvMatches("om OM catJam catJAM jah LO lo LO!", 0, mapOf("jah" to "local"),
            mapOf("om" to "global"), listOf("om", "catJAM", "jah", "LO").associateWith { it }) { _, _, id ->
            hits.add(id)
        }
        assertEquals(listOf("om", "catJAM", "local", "LO"), hits)
    }
}
