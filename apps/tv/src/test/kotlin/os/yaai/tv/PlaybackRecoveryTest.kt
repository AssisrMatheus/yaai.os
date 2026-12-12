package os.yaai.tv

import java.io.IOException
import java.net.SocketException
import java.net.SocketTimeoutException
import java.net.UnknownHostException
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Test

// spec: docs/specs/android-video.spec.md#disk-read-ahead
class PlaybackRecoveryTest {
    @Test fun temporaryLossResumesWithoutDiscardingEarlierFragments() {
        val delays = mutableListOf<Long>()
        var attempts = 0
        val fragments = mutableListOf<Int>()
        recoverRead({ false }, { delays.add(it) }, { null }) {
            attempts++
            when (attempts) {
                1 -> { fragments.add(1); throw SocketException("reset") }
                2 -> throw IOException(UnknownHostException())
                3 -> throw SocketTimeoutException()
                else -> fragments.add(2)
            }
        }
        assertEquals(listOf(1, 2), fragments)
        assertEquals(listOf(250L, 500L, 1000L), delays)
    }

    @Test fun neverRetryRetiredRequestsOrOverridePermanentFailures() {
        var retired = false
        var attempts = 0
        recoverRead({ retired }, { retired = true }, { 503 }) { attempts++; throw IOException() }
        assertEquals(1, attempts)
        for (code in listOf(400, 401, 403, 404, 416, 429)) assertNull(recoveryDelay(SocketException(), code, 1))
        assertNull(recoveryDelay(IOException("Range rejected"), null, 1))
        assertEquals(2000L, recoveryDelay(IOException(), 503, 90))
        assertNull(recoveryDelay(SocketException(), null, 91))
    }
}
