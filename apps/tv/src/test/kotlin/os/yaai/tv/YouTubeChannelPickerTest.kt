package os.yaai.tv

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

// screen: docs/screens/youtube-channel-picker.screen.md
class YouTubeChannelPickerTest {
    @Test fun promptsOncePerViewerAndIgnoresRepliesFromAnEarlierDialog() {
        val prompts = ChannelPrompts<Any>()
        assertTrue(prompts.shouldAsk(1))
        prompts.open(1)
        assertFalse(prompts.shouldAsk(1))
        assertTrue(prompts.shouldAsk(2))
        val earlier = Any()
        prompts.pending = earlier
        prompts.open(1)
        val current = Any()
        prompts.pending = current
        assertFalse(prompts.accepts(earlier, 3, 3))
        assertFalse(prompts.accepts(current, 3, 4))
        assertTrue(prompts.accepts(current, 3, 3))
        prompts.pending = null
        assertFalse(prompts.accepts(current, 3, 3))
    }

    @Test fun fallbackInitialPreservesTheFirstCodePoint() {
        assertEquals("É", channelInitial(" école"))
        assertEquals("🦊", channelInitial("🦊 Studio"))
        assertEquals("", channelInitial(" "))
    }
}
