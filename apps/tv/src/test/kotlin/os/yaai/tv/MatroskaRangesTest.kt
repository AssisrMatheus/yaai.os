package os.yaai.tv

import androidx.media3.datasource.DataSource
import androidx.media3.datasource.DataSpec
import androidx.media3.datasource.TransferListener
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Test

// spec: docs/specs/android-video.spec.md#matroska-attachments
@androidx.media3.common.util.UnstableApi
class MatroskaRangesTest {
    @Test fun attachmentMustFitWithoutIntegerOverflow() {
        val size = 1024 * 1024
        assertNull(attachmentEnd(100, size, -1))
        assertNull(attachmentEnd(-1, size, Long.MAX_VALUE))
        assertNull(attachmentEnd(100, size - 1, Long.MAX_VALUE))
        assertNull(attachmentEnd(Long.MAX_VALUE - 1, size, Long.MAX_VALUE))
        assertNull(attachmentEnd(100, size, size + 99L))
        assertEquals(size + 100L, attachmentEnd(100, size, size + 100L))
        assertEquals(5_080_000_000L, attachmentEnd(5_000_000_000L, 80_000_000, 10_000_000_000L))
    }

    @Test fun shortReadsAreCoalescedAndCloseDropsTheUnreadTail() {
        var calls = 0
        var closed = false
        val source = object : DataSource {
            override fun addTransferListener(listener: TransferListener) = Unit
            override fun getUri() = null
            override fun open(dataSpec: DataSpec) = error("No Android URI required")
            override fun close() { closed = true }
            override fun read(buffer: ByteArray, offset: Int, length: Int): Int {
                calls++
                if (calls > 2) return -1
                val size = minOf(length, 32)
                buffer.fill(calls.toByte(), offset, offset + size)
                return size
            }
        }
        val reader = LibraryWindow(source)
        val out = ByteArray(64 * 1024)
        assertEquals(0, reader.read(out, 0, 0))
        repeat(20) { assertEquals(1, reader.read(out, it, 1)) }
        assertEquals(1, calls)
        reader.close()
        assertEquals(true, closed)
        assertEquals(32, reader.read(out, 0, out.size))
        assertEquals(2, out[0].toInt())
        assertEquals(-1, reader.read(out, 0, 1))
    }
}
