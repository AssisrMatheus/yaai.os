package os.yaai.tv

import android.graphics.Bitmap
import android.media.MediaDataSource
import android.media.MediaMetadataRetriever
import android.net.Uri
import androidx.media3.common.C
import androidx.media3.common.util.UnstableApi
import androidx.media3.datasource.DataSource
import androidx.media3.datasource.DataSpec
import java.io.Closeable
import java.io.IOException

// spec: docs/specs/android-video.spec.md#seek-previews
internal const val PREVIEW_WIDTH = 384
internal const val PREVIEW_HEIGHT = 216

/**
 * Nearby sync frames of a direct original video, read through the player's own approved data source.
 *
 * The frame decoder never sees a URL or credentials: it reads bytes through a [MediaDataSource] backed by [factory],
 * which carries the player's network stack, redirects policy and read-only cache. Call [frame] and [close] from one
 * serial background thread. Frames fit within [PREVIEW_WIDTH] × [PREVIEW_HEIGHT] and every failure reads as `null`.
 *
 * The `current` check of [frame] is also polled from decoder binder threads between reads, so it must be cheap and
 * thread-safe. Each request reads at most 24 MiB within 4 s and the source at most 256 MiB over its life; those limits
 * apply between upstream reads, so one stalled read is bounded by the factory's own timeouts. A container that fails
 * an uninterrupted setup stays unavailable until replaced. Reads reuse one connection and up to 64 recent 64 KiB blocks while
 * scrubbing forward.
 */
@UnstableApi
internal class PreviewFrames(factory: DataSource.Factory, uri: Uri, private val indexed: IndexedPreview?) : Closeable {
    private val bytes = PreviewBytes(SourceWindow(factory, uri))
    private val media = object : MediaDataSource() {
        override fun readAt(position: Long, buffer: ByteArray, offset: Int, size: Int) =
            bytes.read(position, buffer, offset, size)
        override fun getSize() = try { bytes.size() } catch (_: IOException) { -1L }
        // The retriever closes this on release; the bytes stay reusable until this owner closes.
        override fun close() = Unit
    }
    private var retriever: MediaMetadataRetriever? = null
    private var unsupported = false
    private var closed = false

    /** The closest sync frame to [positionMs], or `null` when unavailable or no longer [current]. */
    fun frame(positionMs: Long, current: () -> Boolean): Bitmap? {
        if (closed || unsupported || positionMs < 0 || !current()) return null
        bytes.begin(current)
        if (indexed != null) {
            val image = try { indexed.frame(bytes, positionMs, current) } catch (_: IOException) { null }
                catch (_: RuntimeException) { null }
            if (image == null) return null
            if (current()) return bounded(image)
            image.recycle()
            return null
        }
        val reader = retriever ?: prepare() ?: return null
        val image = try {
            reader.getScaledFrameAtTime(
                positionMs.coerceAtMost(Long.MAX_VALUE / 1000) * 1000,
                MediaMetadataRetriever.OPTION_CLOSEST_SYNC,
                PREVIEW_WIDTH,
                PREVIEW_HEIGHT,
            )
        } catch (_: RuntimeException) {
            null
        }
        // An interrupted read may leave the decoder in a sticky error state, so start a fresh one next time.
        if (bytes.interrupted) {
            android.util.Log.d("YaaiPlayback", bytes.stats())
            release()
        }
        if (image == null) return null
        if (!current()) {
            image.recycle()
            return null
        }
        return bounded(image)
    }

    private fun prepare(): MediaMetadataRetriever? {
        val reader = try { MediaMetadataRetriever() } catch (_: RuntimeException) { return null }
        return try {
            reader.setDataSource(media)
            reader.also { retriever = it }
        } catch (_: RuntimeException) {
            releaseReader(reader)
            // Only a complete, uninterrupted read proves the container cannot be decoded here.
            if (!bytes.interrupted) {
                unsupported = true
                android.util.Log.d("YaaiPlayback", "Preview frames unsupported")
            }
            null
        }
    }

    private fun bounded(image: Bitmap): Bitmap {
        if (image.width <= PREVIEW_WIDTH && image.height <= PREVIEW_HEIGHT) return image
        val (width, height) = previewSize(image.width, image.height)
        return Bitmap.createScaledBitmap(image, width, height, true).also { if (it !== image) image.recycle() }
    }

    private fun releaseReader(reader: MediaMetadataRetriever) {
        try { reader.release() } catch (_: IOException) { } catch (_: RuntimeException) { }
    }

    private fun release() {
        retriever?.let(::releaseReader)
        retriever = null
    }

    override fun close() {
        if (closed) return
        closed = true
        try { release() } finally { bytes.close() }
    }
}

/** The largest size within the preview bounds with the aspect ratio of [width] × [height]; at least 1 × 1. */
internal fun previewSize(width: Int, height: Int): Pair<Int, Int> {
    if (width <= 0 || height <= 0) return 1 to 1
    if (width <= PREVIEW_WIDTH && height <= PREVIEW_HEIGHT) return width to height
    val scale = minOf(PREVIEW_WIDTH.toDouble() / width, PREVIEW_HEIGHT.toDouble() / height)
    return (width * scale).toInt().coerceIn(1, PREVIEW_WIDTH) to (height * scale).toInt().coerceIn(1, PREVIEW_HEIGHT)
}

/** A sequential reader that can restart at any offset. [open] returns the bytes remaining, or -1 when unknown. */
internal interface ByteWindow : Closeable {
    fun open(position: Long): Long
    fun read(buffer: ByteArray, offset: Int, length: Int): Int
}

@UnstableApi
private class SourceWindow(factory: DataSource.Factory, private val uri: Uri) : ByteWindow {
    private val source = factory.createDataSource()

    override fun open(position: Long): Long {
        val remaining = source.open(DataSpec.Builder().setUri(uri).setPosition(position).build())
        return if (remaining == C.LENGTH_UNSET.toLong()) -1L else remaining
    }

    override fun read(buffer: ByteArray, offset: Int, length: Int) = source.read(buffer, offset, length)

    override fun close() = source.close()
}

/**
 * Random access over a [ByteWindow] with a bounded block, a known length, and per frame byte, time and currency limits.
 *
 * The decoder calls [read] and [size] on its own binder threads, so every method is synchronized. Each refusal is a
 * [Refused] with fixed text, never the cause, so diagnostics carry no address or server message.
 */
internal class PreviewBytes(
    private val window: ByteWindow,
    private val clock: () -> Long = System::nanoTime,
    private val limits: Limits = Limits(),
) : Closeable {
    data class Limits(
        val block: Int = 64 * 1024,
        val skip: Long = 16L * 1024,
        val frameBytes: Long = 24L * 1024 * 1024,
        val totalBytes: Long = 256L * 1024 * 1024,
        val frameNanos: Long = 4_000_000_000L,
    )

    private class Block(val data: ByteArray, var start: Long = 0L, var length: Int = 0)
    private val recent = ArrayDeque<Block>()
    private var block = ByteArray(limits.block)
    private var opens = 0
    private var high = 0L
    private var jumps = 0L

    @Synchronized
    fun stats() = "Preview bytes=$spent opens=$opens high=$high skipped=$jumps"
    private var blockStart = 0L
    private var blockLength = 0
    private var length = -1L
    private var probed = false
    private var cursor = -1L
    private var spent = 0L
    private var total = 0L
    private var deadline = 0L
    private var current: () -> Boolean = { false }
    private var closed = false

    /** Whether a read was refused or failed since the last [begin]. */
    @get:Synchronized
    var interrupted = false
        private set

    /** Starts the limits of one frame request that stays wanted while [current] holds. */
    @Synchronized
    fun begin(current: () -> Boolean) {
        this.current = current
        opens = 0
        high = 0L
        jumps = 0L
        spent = 0
        deadline = clock() + limits.frameNanos
        interrupted = false
    }

    /** The total length in bytes, or -1 while it is unknown. */
    @Synchronized
    fun size(): Long {
        if (!probed) guarded { reopen(0) }
        return length
    }

    /** Copies up to [size] bytes at [position], returning -1 at the end. */
    @Synchronized
    fun read(position: Long, buffer: ByteArray, offset: Int, size: Int): Int = guarded {
        guard(false)
        if (position < 0 || offset < 0 || size < 0 || size > buffer.size - offset) throw Refused("Invalid read")
        if (size == 0) return@guarded 0
        if (size() < 0) throw Refused("Unknown length")
        if (position >= length) return@guarded -1
        high = maxOf(high, position)
        if (position < blockStart || position >= blockStart + blockLength) {
            val hit = recent.lastOrNull { position >= it.start && position - it.start < it.length }
            if (hit == null) fill(position) else {
                block = hit.data
                blockStart = hit.start
                blockLength = hit.length
            }
        }
        val count = minOf(size.toLong(), blockStart + blockLength - position).toInt()
        System.arraycopy(block, (position - blockStart).toInt(), buffer, offset, count)
        count
    }

    private fun fill(position: Long) {
        blockLength = 0
        val next = if (recent.size == 64) recent.removeFirst() else Block(ByteArray(limits.block))
        block = next.data
        if (cursor < 0 || position < cursor || position - cursor > limits.skip) reopen(position)
        jumps += position - cursor
        while (cursor < position) pull(minOf(block.size.toLong(), position - cursor).toInt())
        blockStart = position
        blockLength = pull(minOf(block.size.toLong(), length - position).toInt())
        next.start = blockStart
        next.length = blockLength
        recent.addLast(next)
    }

    /** Reads up to [want] bytes into the block, counting them against both budgets. */
    private fun pull(want: Int): Int {
        guard()
        val available = minOf(want.toLong(), limits.frameBytes - spent, limits.totalBytes - total)
        val count = window.read(block, 0, available.toInt())
        if (count <= 0) throw Refused("Short read")
        spent += count
        total += count
        cursor += count
        guard(false)
        return count
    }

    private fun reopen(position: Long) {
        guard()
        drop()
        cursor = position
        opens++
        val remaining = window.open(position)
        if (!probed) length = if (remaining >= 0) position + remaining else -1
        probed = true
    }

    private fun guard(upstream: Boolean = true) {
        if (closed) throw Refused("Closed")
        if (upstream && (spent >= limits.frameBytes || total >= limits.totalBytes)) throw Refused("Read budget")
        if (clock() - deadline > 0) throw Refused("Deadline")
        if (!current()) throw Refused("Cancelled")
    }

    private fun drop() {
        if (cursor < 0) return
        cursor = -1
        try { window.close() } catch (_: IOException) { } catch (_: RuntimeException) { }
    }

    private inline fun <T> guarded(action: () -> T): T = try {
        action()
    } catch (e: Exception) {
        // Any failure leaves the window at an unknown offset and must not escape onto a decoder thread unchecked.
        interrupted = true
        recent.clear()
        drop()
        blockLength = 0
        throw e as? Refused ?: Refused("Read failed")
    }

    /** A refusal with fixed text; upstream causes are dropped so their addresses and messages stay private. */
    class Refused(message: String) : IOException(message)

    @Synchronized
    override fun close() {
        closed = true
        recent.clear()
        drop()
        blockLength = 0
    }
}
