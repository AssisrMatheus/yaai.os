package os.yaai.tv

import java.io.EOFException
import java.io.IOException
import java.net.SocketException
import java.net.SocketTimeoutException
import java.net.UnknownHostException

// spec: docs/specs/android-video.spec.md#disk-read-ahead
internal const val RECOVERY_ATTEMPTS = 90

/** Do not retry a rejected origin, bad byte interval, expired authorization or exhausted disk. */
internal fun recoveryDelay(error: IOException, status: Int?, attempt: Int): Long? {
    if (attempt !in 1..RECOVERY_ATTEMPTS) return null
    val transient = if (status != null) {
        status == 408 || status == 500 || status in 502..504
    } else generateSequence<Throwable>(error) { it.cause }.take(8).any {
        it is SocketException || it is SocketTimeoutException || it is UnknownHostException || it is EOFException
    }
    return if (transient) minOf(2000L, 250L shl minOf(3, attempt - 1)) else null
}

/** Retry from the cache's first missing range, keeping any committed fragments. */
internal fun recoverRead(
    retired: () -> Boolean,
    delay: (Long) -> Unit,
    status: (IOException) -> Int?,
    read: () -> Unit
) {
    var attempt = 0
    while (!retired()) {
        try {
            read()
            return
        } catch (error: IOException) {
            if (retired()) return
            delay(recoveryDelay(error, status(error), ++attempt) ?: throw error)
        }
    }
}
