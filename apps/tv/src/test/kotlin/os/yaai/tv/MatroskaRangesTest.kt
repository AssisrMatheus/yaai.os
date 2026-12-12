package os.yaai.tv

import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Test

// spec: docs/specs/android-video.spec.md#matroska-attachments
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
}
