package os.yaai.tv

import org.junit.Assert.assertFalse
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test

// spec: docs/specs/android-video.spec.md#styled-dialogue
class StyledDialogueTest {
    @Test fun ignoreLargeEditorDataAndRetainStyles() {
        val header = "[V4+ Styles]\r\nStyle: Default,Sans,30\r\n[Events]\r\n" + "x".repeat(400000)
        assertEquals("[V4+ Styles]\nStyle: Default,Sans,30", styleHeader(header.toByteArray()))
        assertEquals("", styleHeader("x".repeat(140000).toByteArray()))
    }

    @Test fun matchOriginalCueBeforeSuppressingDrawings() {
        assertEquals("m 0 0 l 1 1Hello", nativeDialogue("""{\p1}m 0 0 l 1 1{\p0}Hello"""))
        assertEquals("a\nb\nc\u00a0d", nativeDialogue("""a\Nb\nc\hd"""))
        assertEquals("a{b", nativeDialogue("a{b"))
        val long = "a".repeat(17 * 1024)
        assertEquals(long, nativeDialogue(long))
    }

    @Test fun karaokeSurvivesOverlapAndSeek() {
        val anchors = DialogueAnchors()
        for (slice in listOf(0L, 1000L, 2000L)) {
            assertEquals(0L, anchors.anchor(1, slice, 0))
            if (slice == 1000L) assertEquals(1000L, anchors.anchor(2, slice, 0))
            anchors.finish()
        }
        anchors.clear()
        assertEquals(0L, anchors.anchor(1, 1500, -1500))
        anchors.clear()
        assertEquals(0L, anchors.anchor(1, 3000, -3000))
        anchors.finish()
        assertEquals(4000L, anchors.anchor(3, 4000, 0))
    }

    @Test fun duplicateArtAndRepeatedSpeechMatchTheirOwnEvents() {
        val art = DialogueEvent(1, "m 0 0", 0, 2000, true, "art")
        assertTrue(activeEvents(listOf(art, art), 500, 2).all { it.silent })
        assertEquals(2, activeEvents(listOf(art, art), 500, 2).size)
        val a = DialogueEvent(2, "Hi", 0, 1000, false, "a")
        val b = DialogueEvent(3, "Hi", 1000, 2000, false, "b")
        assertEquals(listOf(b), activeEvents(listOf(a, b), 1000, 1))
        assertTrue(activeEvents(listOf(a, a), 500, 1).isEmpty())
    }

    @Test fun runsRespectUtf16Boundaries() {
        val text = "a🎬日"
        assertTrue(validRun(text, 1, 3))
        assertTrue(validRun(text, 0, 4))
        assertFalse(validRun(text, 2, 3))
        assertFalse(validRun(text, 0, 2))
        assertFalse(validRun(text, 0, 5))
        assertFalse(validRun(text, -1, 0))
        assertFalse(validRun(text, 1, 1))
    }
}
