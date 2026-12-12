package os.yaai.tv

import java.io.IOException
import org.junit.Assert.assertArrayEquals
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Assert.fail
import org.junit.Test

// spec: docs/specs/android-video.spec.md#seek-previews
class PreviewFramesTest {
    private class Window(private val data: ByteArray, private val known: Boolean = true) : ByteWindow {
        val opens = mutableListOf<Long>()
        var served = 0L
        var closes = 0
        var refuseOpen = false
        var failure: IOException? = null
        private var at = -1L

        override fun open(position: Long): Long {
            opens += position
            if (refuseOpen) throw IOException()
            at = position
            return if (known) data.size - position else -1
        }

        override fun read(buffer: ByteArray, offset: Int, length: Int): Int {
            failure?.let { throw it }
            check(at >= 0) { "read before open" }
            val count = minOf(length.toLong(), data.size - at).toInt()
            if (count == 0) return -1
            System.arraycopy(data, at.toInt(), buffer, offset, count)
            at += count
            served += count
            return count
        }

        override fun close() {
            closes++
            at = -1
        }
    }

    private val data = ByteArray(4096) { (it % 251).toByte() }
    private val limits = PreviewBytes.Limits(block = 64, skip = 128, frameBytes = 1024, totalBytes = 3000, frameNanos = 100)
    private var now = 0L
    private var wanted = true

    private fun bytes(window: Window) = PreviewBytes(window, { now }, limits).also { it.begin { wanted } }

    private fun PreviewBytes.at(position: Long, size: Int): ByteArray {
        val buffer = ByteArray(size)
        assertEquals(size, read(position, buffer, 0, size))
        return buffer
    }

    private fun refused(action: () -> Unit): String {
        try {
            action()
        } catch (e: PreviewBytes.Refused) {
            assertNull(e.cause)
            return e.message.orEmpty()
        }
        fail("read was not refused")
        error("unreachable")
    }

    @Test fun smallReadsShareOneConnectionAndBlock() {
        val window = Window(data)
        val bytes = bytes(window)
        assertEquals(4096L, bytes.size())
        assertArrayEquals(data.copyOfRange(0, 8), bytes.at(0, 8))
        assertArrayEquals(data.copyOfRange(8, 40), bytes.at(8, 32))
        assertEquals(listOf(0L), window.opens)
        assertEquals(64L, window.served)
    }

    @Test fun nearForwardSeeksSkipWhileFarOrBackwardSeeksReopen() {
        val window = Window(data)
        val bytes = bytes(window)
        bytes.at(0, 8)
        assertArrayEquals(data.copyOfRange(160, 168), bytes.at(160, 8))
        assertEquals(listOf(0L), window.opens)
        bytes.at(2000, 8)
        bytes.at(100, 8)
        assertEquals(listOf(0L, 2000L, 100L), window.opens)
        assertFalse(bytes.interrupted)
    }

    @Test fun probingDistantMetadataKeepsThePlaybackWindowOpen() {
        val window = Window(data)
        val bytes = bytes(window)
        bytes.at(0, 8)
        bytes.at(2000, 8)
        assertArrayEquals(data.copyOfRange(4, 12), bytes.at(4, 8))
        assertArrayEquals(data.copyOfRange(2064, 2072), bytes.at(2064, 8))
        assertEquals(listOf(0L, 2000L), window.opens)
    }

    @Test fun shortReadsStopAtTheKnownEnd() {
        val bytes = bytes(Window(data))
        val buffer = ByteArray(32)
        assertEquals(6, bytes.read(4090, buffer, 0, 32))
        assertEquals(-1, bytes.read(4096, buffer, 0, 32))
        assertEquals(0, bytes.read(10, buffer, 0, 0))
    }

    @Test fun unknownLengthIsProbedOnceAndRefused() {
        val window = Window(data, known = false)
        val bytes = bytes(window)
        assertEquals(-1L, bytes.size())
        assertEquals(-1L, bytes.size())
        assertEquals("Unknown length", refused { bytes.read(0, ByteArray(8), 0, 8) })
        assertEquals(listOf(0L), window.opens)
        assertEquals(0L, window.served)
    }

    @Test fun staleRequestsStopReadingAndTheNextRequestResumes() {
        val window = Window(data)
        val bytes = bytes(window)
        bytes.at(0, 8)
        wanted = false
        assertEquals("Cancelled", refused { bytes.read(1000, ByteArray(8), 0, 8) })
        assertTrue(bytes.interrupted)
        wanted = true
        bytes.begin { wanted }
        assertFalse(bytes.interrupted)
        assertArrayEquals(data.copyOfRange(1000, 1008), bytes.at(1000, 8))
    }

    @Test fun eachRequestHasADeadline() {
        val bytes = bytes(Window(data))
        bytes.at(0, 8)
        now = 101
        assertEquals("Deadline", refused { bytes.read(1000, ByteArray(8), 0, 8) })
        bytes.begin { wanted }
        bytes.at(1000, 8)
    }

    @Test fun eachRequestAndTheWholeSourceHaveByteBudgets() {
        val window = Window(data)
        val bytes = bytes(window)
        // Sequential skips count against the request budget too.
        assertEquals("Read budget", refused { for (p in 0L until 4096L step 100) bytes.at(p, 8) })
        assertEquals(limits.frameBytes, window.served)
        val attempts = window.opens.size
        repeat(5) { assertEquals("Read budget", refused { bytes.at(0, 8) }) }
        assertEquals(attempts, window.opens.size)
        assertEquals(limits.frameBytes, window.served)
        repeat(3) {
            bytes.begin { wanted }
            try { for (p in 0L until 4096L step 100) bytes.at(p, 8) } catch (_: PreviewBytes.Refused) { }
        }
        val opens = window.opens.size
        bytes.begin { wanted }
        assertEquals("Read budget", refused { bytes.read(0, ByteArray(8), 0, 8) })
        assertEquals(opens, window.opens.size)
        assertEquals(limits.totalBytes, window.served)
    }

    @Test fun cachedReadsStillObserveTheDeadlineAndCancellation() {
        val bytes = bytes(Window(data))
        bytes.at(0, 8)
        wanted = false
        assertEquals("Cancelled", refused { bytes.at(0, 8) })
        wanted = true
        bytes.begin { wanted }
        bytes.at(0, 8)
        now = 101
        assertEquals("Deadline", refused { bytes.at(0, 8) })
    }

    @Test fun failedOpenReleasesPartialConnection() {
        val window = Window(data)
        val bytes = bytes(window)
        window.refuseOpen = true
        assertEquals("Read failed", refused { bytes.at(0, 8) })
        assertEquals(1, window.closes)
        window.refuseOpen = false
        bytes.begin { wanted }
        bytes.at(0, 8)
    }

    @Test fun upstreamFailuresHideTheirTextAndReopen() {
        val window = Window(data)
        val bytes = bytes(window)
        bytes.at(0, 8)
        window.failure = IOException("https://secret.invalid/token")
        assertEquals("Read failed", refused { bytes.read(500, ByteArray(8), 0, 8) })
        window.failure = null
        bytes.begin { wanted }
        bytes.at(500, 8)
        assertEquals(listOf(0L, 500L, 500L), window.opens)
    }

    @Test fun invalidReadsAreRefused() {
        val bytes = bytes(Window(data))
        assertEquals("Invalid read", refused { bytes.read(-1, ByteArray(8), 0, 8) })
        assertEquals("Invalid read", refused { bytes.read(0, ByteArray(8), 4, 8) })
        assertEquals("Invalid read", refused { bytes.read(0, ByteArray(8), -1, 1) })
    }

    @Test fun closingReleasesTheConnectionAndRefusesLaterReads() {
        val window = Window(data)
        val bytes = bytes(window)
        bytes.at(0, 8)
        bytes.close()
        bytes.close()
        assertEquals(1, window.closes)
        assertEquals("Closed", refused { bytes.read(0, ByteArray(8), 0, 8) })
        assertEquals(listOf(0L), window.opens)
    }

    @Test fun previewsFitTheBoundsAndKeepTheirShape() {
        assertEquals(384 to 216, previewSize(3840, 2160))
        assertEquals(384 to 160, previewSize(1920, 800))
        assertEquals(121 to 216, previewSize(1080, 1920))
        assertEquals(320 to 180, previewSize(320, 180))
        assertEquals(1 to 1, previewSize(0, 1080))
        assertEquals(384 to 1, previewSize(100000, 10))
    }
}
