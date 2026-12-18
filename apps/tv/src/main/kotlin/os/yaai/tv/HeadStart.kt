package os.yaai.tv

import android.net.Uri
import androidx.media3.common.C
import androidx.media3.common.util.UnstableApi
import androidx.media3.datasource.DataSource
import androidx.media3.datasource.DataSpec
import androidx.media3.datasource.TransferListener
import java.io.IOException
import java.util.concurrent.Executors
import java.util.concurrent.ScheduledFuture
import java.util.concurrent.TimeUnit
import okhttp3.HttpUrl.Companion.toHttpUrlOrNull
import okhttp3.OkHttpClient

// spec: docs/specs/tv-prefetch.spec.md#opening-bytes
// The window size RecordingRanges uses, so each stored window answers one whole player request.
private const val HEAD_WINDOW = 2L * 1024 * 1024
private const val VIDEO_HEAD = 3 * HEAD_WINDOW
private const val AUDIO_HEAD = HEAD_WINDOW
private const val HEAD_LIFETIME_MS = 5L * 60 * 1000

/** The size of the window RecordingRanges requests at [position] when the player starts at 0, or null past [limit]. */
// spec: docs/specs/tv-prefetch.spec.md#opening-bytes
internal fun headWindow(position: Long, limit: Long, total: Long?): Long? {
    val end = minOf(limit, total ?: Long.MAX_VALUE)
    return minOf(HEAD_WINDOW, end - position).takeIf { it > 0 }
}

/** Bytes `[position, position + length)` of one stream, held in validated windows starting at 0. */
internal class HeadSlice(private val windows: List<ByteArray>, val total: Long, val position: Long, val length: Long) {
    /** Copy up to [count] bytes starting [offset] bytes into this slice. */
    fun copy(offset: Long, buffer: ByteArray, at: Int, count: Int): Int {
        var source = position + offset
        var written = 0
        val wanted = minOf(count.toLong(), length - offset).toInt()
        for (window in windows) {
            if (written == wanted) break
            if (source >= window.size) {
                source -= window.size
                continue
            }
            val part = minOf(wanted - written, window.size - source.toInt())
            System.arraycopy(window, source.toInt(), buffer, at + written, part)
            written += part
            source = 0
        }
        return written
    }
}

/** The opening bytes of one prepared recording. Every method is safe from any thread. */
// spec: docs/specs/tv-prefetch.spec.md#opening-bytes
internal class HeadStore(private val now: () -> Long) {
    private class Stream(val total: Long, val windows: List<ByteArray>, val complete: Boolean) {
        val end = windows.sumOf { it.size.toLong() }
    }

    private class Entry(val viewer: Long, val recording: String, val generation: Long, val expires: Long) {
        val streams = HashMap<String, Stream>()
    }

    private var generation = 0L
    private var entry: Entry? = null

    /** Replace any earlier recording and return the generation its reads must carry. */
    @Synchronized
    fun begin(viewer: Long, recording: String): Long {
        generation += 1
        entry = Entry(viewer, recording, generation, now() + HEAD_LIFETIME_MS)
        return generation
    }

    @Synchronized
    fun current(generation: Long): Boolean = live()?.generation == generation

    /** Append one whole validated window. A window that does not continue the stream is refused. */
    @Synchronized
    fun append(generation: Long, key: String, position: Long, total: Long, window: ByteArray): Boolean {
        val owner = live()?.takeIf { it.generation == generation } ?: return false
        val stream = owner.streams[key]
        if ((stream?.end ?: 0L) != position || (stream != null && (stream.total != total || stream.complete))) return false
        owner.streams[key] = Stream(total, stream?.windows.orEmpty() + window, false)
        return true
    }

    /** Mark the stream fully read, so a later request past its end means playback moved on. */
    @Synchronized
    fun finish(generation: Long, key: String) {
        val owner = live()?.takeIf { it.generation == generation } ?: return
        val stream = owner.streams[key] ?: return
        owner.streams[key] = Stream(stream.total, stream.windows, true)
    }

    /** Serve a request only when the stored bytes cover all of it. Reading past a complete stream drops everything. */
    @Synchronized
    fun take(viewer: Long, recording: String, key: String, position: Long, length: Long): HeadSlice? {
        val owner = live() ?: return null
        if (owner.viewer != viewer || owner.recording != recording) {
            clear()
            return null
        }
        val stream = owner.streams[key] ?: return null
        if (position < 0 || length <= 0) return null
        if (position <= stream.end - length) return HeadSlice(stream.windows, stream.total, position, length)
        if (stream.complete) clear()
        return null
    }

    @Synchronized
    fun expire(generation: Long) {
        if (entry?.generation == generation) clear()
    }

    @Synchronized
    fun clear() {
        generation += 1
        entry = null
    }

    private fun live(): Entry? {
        val owner = entry ?: return null
        if (now() < owner.expires) return owner
        clear()
        return null
    }
}

/** Reads the first ranges of one prepared YouTube recording into memory, at most 8 MiB, one recording at a time. */
// spec: docs/specs/tv-prefetch.spec.md#opening-bytes
@UnstableApi
internal object HeadStart {
    val store = HeadStore { System.nanoTime() / 1_000_000 }
    private val worker by lazy {
        Executors.newSingleThreadScheduledExecutor { task -> Thread(task, "head-start").apply { isDaemon = true } }
    }
    private val client by lazy { OkHttpClient() }
    private var expiry: ScheduledFuture<*>? = null

    fun prepare(viewer: Long, recording: String, video: String, audio: String?, agent: String?) {
        // One lock orders the generation and its expiry timer, so a racing prepare cannot keep stale bytes alive.
        val generation = synchronized(this) {
            store.begin(viewer, recording).also { generation ->
                expiry?.cancel(false)
                expiry = worker.schedule({ store.expire(generation) }, HEAD_LIFETIME_MS, TimeUnit.MILLISECONDS)
            }
        }
        worker.execute {
            if (read(generation, viewer, recording, video, VIDEO_HEAD, agent) && audio != null) {
                read(generation, viewer, recording, audio, AUDIO_HEAD, agent)
            }
        }
    }

    fun clear() {
        synchronized(this) {
            store.clear()
            expiry?.cancel(false)
            expiry = null
        }
    }

    /** Read one stream window by window, as RecordingRanges would. Any failure stops this recording without retry. */
    private fun read(generation: Long, viewer: Long, recording: String, address: String, limit: Long, agent: String?): Boolean {
        val origin = address.toHttpUrlOrNull() ?: return false
        if (!origin.isHttps || origin.port != 443 || !origin.host.endsWith(".googlevideo.com") ||
            origin.encodedPath != "/videoplayback" || !permitted(origin, origin)) return false
        val key = RecordingCache(viewer, "youtube", recording, emptyMap()).resource(address)
        val source = transport(client, origin, emptyMap(), agent).createDataSource()
        val uri = Uri.parse(address)
        var position = 0L
        var total: Long? = null
        while (true) {
            val size = headWindow(position, limit, total) ?: break
            if (!store.current(generation)) return false
            val length: Long
            val window: ByteArray
            try {
                source.open(DataSpec.Builder().setUri(uri).setPosition(position).setLength(size).build())
                val range = source.responseHeaders.entries.firstOrNull { it.key.equals("Content-Range", true) }
                    ?.value?.singleOrNull()
                length = recordingSize(range, position, size, total) ?: return false
                window = ByteArray(minOf(size, length - position).toInt())
                if (!fill(source, window, generation)) return false
            } catch (_: IOException) {
                return false
            } finally {
                source.close()
            }
            total = length
            if (!store.append(generation, key, position, length, window)) return false
            position += window.size
        }
        store.finish(generation, key)
        return true
    }

    private fun fill(source: DataSource, window: ByteArray, generation: Long): Boolean {
        var filled = 0
        while (filled < window.size) {
            if (!store.current(generation)) return false
            val count = source.read(window, filled, window.size - filled)
            if (count == C.RESULT_END_OF_INPUT) return false
            filled += count
        }
        return true
    }
}

/** Serves a public YouTube recording request from [HeadStart] when it covers the whole range, else the network. */
// spec: docs/specs/tv-prefetch.spec.md#opening-bytes
@UnstableApi
internal class HeadStartSource(
    private val input: DataSource,
    private val viewer: Long,
    private val recording: String,
    private val store: HeadStore = HeadStart.store,
) : DataSource {
    private val keys = RecordingCache(viewer, "youtube", recording, emptyMap())
    private var slice: HeadSlice? = null
    private var uri: Uri? = null
    private var offset = 0L

    override fun addTransferListener(transferListener: TransferListener) = input.addTransferListener(transferListener)

    override fun open(dataSpec: DataSpec): Long {
        val found = if (dataSpec.length == C.LENGTH_UNSET.toLong()) null
            else store.take(viewer, recording, keys.resource(dataSpec.uri.toString()), dataSpec.position, dataSpec.length)
        if (found == null) return input.open(dataSpec)
        slice = found
        uri = dataSpec.uri
        offset = 0
        return found.length
    }

    override fun read(buffer: ByteArray, offset: Int, length: Int): Int {
        val held = slice ?: return input.read(buffer, offset, length)
        if (length == 0) return 0
        if (this.offset == held.length) return C.RESULT_END_OF_INPUT
        val count = held.copy(this.offset, buffer, offset, length)
        this.offset += count
        return count
    }

    override fun getUri(): Uri? = if (slice != null) uri else input.uri

    override fun getResponseHeaders(): Map<String, List<String>> {
        val held = slice ?: return input.responseHeaders
        val last = held.position + held.length - 1
        return mapOf("Content-Range" to listOf("bytes ${held.position}-$last/${held.total}"))
    }

    override fun close() {
        if (slice == null) input.close()
        slice = null
        uri = null
        offset = 0
    }
}
