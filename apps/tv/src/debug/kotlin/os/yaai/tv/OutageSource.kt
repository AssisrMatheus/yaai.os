package os.yaai.tv

import android.net.Uri
import android.os.SystemClock
import androidx.media3.common.C
import androidx.media3.common.util.UnstableApi
import androidx.media3.datasource.DataSource
import androidx.media3.datasource.DataSpec
import androidx.media3.datasource.TransferListener
import java.io.InterruptedIOException
import java.net.SocketException
import java.nio.ByteBuffer
import java.nio.ByteOrder
import java.util.concurrent.atomic.AtomicInteger
import java.util.concurrent.atomic.AtomicLong

// screen: docs/screens/vision-gallery.screen.md
@UnstableApi
internal class OutageSource : DataSource.Factory {
    private val start = AtomicLong()
    private val failures = AtomicInteger()
    private val elapsed get() = SystemClock.elapsedRealtime() - start.get()
    private val offline get() = elapsed in 5000 until 13000
    val status get() = when {
        start.get() == 0L || elapsed < 5000 -> "Connected"
        offline -> "Offline"
        else -> "Reconnected"
    } + "   " + failures.get()

    private val bytes = 180 * 48000 * 4
    private val header = ByteBuffer.allocate(44).order(ByteOrder.LITTLE_ENDIAN)
        .put("RIFF".toByteArray()).putInt(bytes + 36).put("WAVEfmt ".toByteArray())
        .putInt(16).putShort(1).putShort(2).putInt(48000).putInt(192000).putShort(4).putShort(16)
        .put("data".toByteArray()).putInt(bytes).array()

    private fun checkLink() {
        if (offline) {
            failures.incrementAndGet()
            throw SocketException("Fixture offline")
        }
    }

    override fun createDataSource() = object : DataSource {
        private var address: Uri? = null
        private var offset = 0
        private var end = 0
        override fun addTransferListener(listener: TransferListener) = Unit
        override fun getUri() = address
        override fun close() { address = null }

        override fun open(spec: DataSpec): Long {
            start.compareAndSet(0, SystemClock.elapsedRealtime())
            checkLink()
            address = spec.uri
            end = bytes + header.size
            offset = minOf(spec.position, end.toLong()).toInt()
            if (spec.length >= 0) end = minOf(end.toLong(), offset + spec.length).toInt()
            return (end - offset).toLong()
        }

        override fun read(buffer: ByteArray, target: Int, length: Int): Int {
            if (length == 0) return 0
            if (offset >= end) return C.RESULT_END_OF_INPUT
            try {
                Thread.sleep(4)
            } catch (_: InterruptedException) {
                Thread.currentThread().interrupt()
                throw InterruptedIOException()
            }
            checkLink()
            val size = minOf(8192, length, end - offset)
            buffer.fill(0, target, target + size)
            if (offset < header.size) header.copyInto(buffer, target, offset, minOf(header.size, offset + size))
            offset += size
            return size
        }
    }
}
