package os.yaai.tv

import android.app.Activity
import android.content.Context
import android.net.Uri
import android.os.Environment
import android.os.Handler
import android.os.Looper
import android.os.StatFs
import android.view.SurfaceView
import android.view.View
import androidx.media3.common.AudioAttributes
import androidx.media3.common.C
import androidx.media3.common.util.UriUtil
import androidx.media3.exoplayer.hls.HlsManifest
import androidx.media3.exoplayer.hls.offline.HlsDownloader
import androidx.media3.exoplayer.hls.playlist.HlsMediaPlaylist
import androidx.media3.exoplayer.hls.HlsMediaSource
import androidx.media3.common.MediaItem
import androidx.media3.common.MimeTypes
import androidx.media3.common.PlaybackException
import androidx.media3.common.Player
import androidx.media3.common.TrackSelectionOverride
import androidx.media3.common.VideoSize
import androidx.media3.common.text.CueGroup
import androidx.media3.common.util.UnstableApi
import androidx.media3.database.StandaloneDatabaseProvider
import androidx.media3.datasource.DataSink
import androidx.media3.datasource.DataSource
import androidx.media3.datasource.DataSpec
import androidx.media3.datasource.cache.Cache
import androidx.media3.datasource.cache.CacheDataSink
import androidx.media3.datasource.cache.CacheDataSource
import androidx.media3.datasource.cache.CacheWriter
import androidx.media3.datasource.cache.ContentMetadata
import androidx.media3.datasource.cache.ContentMetadataMutations
import androidx.media3.datasource.cache.LeastRecentlyUsedCacheEvictor
import androidx.media3.datasource.cache.SimpleCache
import androidx.media3.datasource.HttpDataSource
import androidx.media3.datasource.okhttp.OkHttpDataSource
import androidx.media3.exoplayer.upstream.DefaultLoadErrorHandlingPolicy
import androidx.media3.exoplayer.upstream.LoadErrorHandlingPolicy.LoadErrorInfo
import androidx.media3.exoplayer.DefaultLoadControl
import androidx.media3.exoplayer.upstream.DefaultAllocator
import androidx.media3.exoplayer.DefaultRenderersFactory
import androidx.media3.exoplayer.ExoPlayer
import androidx.media3.exoplayer.offline.DefaultDownloaderFactory
import androidx.media3.exoplayer.offline.DownloadHelper
import androidx.media3.exoplayer.offline.DownloadRequest
import androidx.media3.exoplayer.offline.Downloader
import androidx.media3.exoplayer.source.DefaultMediaSourceFactory
import androidx.media3.exoplayer.source.MergingMediaSource
import androidx.media3.ui.SubtitleView
import java.io.File
import java.io.IOException
import java.util.concurrent.CancellationException
import java.util.concurrent.Executor
import java.util.concurrent.Executors
import java.util.concurrent.LinkedBlockingQueue
import java.util.concurrent.ThreadPoolExecutor
import java.util.concurrent.TimeUnit
import java.util.concurrent.atomic.AtomicInteger
import kotlin.math.roundToInt
import okhttp3.Headers.Companion.toHeaders
import okhttp3.Call
import okhttp3.EventListener
import okhttp3.HttpUrl
import okhttp3.HttpUrl.Companion.toHttpUrlOrNull
import okhttp3.OkHttpClient

// spec: docs/specs/android-video.spec.md#lifetime-and-playback
private const val MIB = 1024 * 1024
private const val RECORDING_AHEAD_MS = 15 * 60 * 1000

internal fun sampleTarget(heap: Long, live: Boolean = false): Int =
    if (live || heap < 192L * MIB) minOf(heap / 4, 48L * MIB).toInt()
    else minOf(heap / 8 * 3, 72L * MIB).toInt()

internal fun bufferWindow(live: Boolean) = if (live) 50_000 else RECORDING_AHEAD_MS

private const val MAX_REDIRECTS = 5
private const val FRAGMENT = 2L * 1024 * 1024
private const val MINIMUM_RESERVE = 512L * 1024 * 1024
private const val MAX_SPEED = 1.75f
private const val STREAM_LIMIT = 2
private const val MANIFEST_PREFIX = "manifest/"

// spec: docs/specs/android-video.spec.md#transport
// spec: docs/specs/live-tv.spec.md#playback
internal fun iptvTarget(origin: HttpUrl, target: HttpUrl): Boolean =
    (!origin.isHttps || target.isHttps) && target.username.isEmpty() && target.password.isEmpty() && target.fragment == null

private fun HttpUrl.secure() = isHttps && username.isEmpty() && password.isEmpty() && fragment == null
private fun HttpUrl.googleVideo() = port == 443 && host.endsWith(".googlevideo.com")

// spec: docs/specs/twitch.spec.md#playback
internal fun twitchTarget(origin: HttpUrl, target: HttpUrl) =
    origin.secure() && origin.host == "usher.ttvnw.net" && origin.port == 443 &&
        origin.encodedPath.startsWith("/api/channel/hls/") && target.secure() &&
        target.port == 443 && target.host.endsWith(".ttvnw.net")

/** Check both the initial request and every redirected or manifest-supplied target. */
internal fun permitted(origin: HttpUrl, target: HttpUrl, authenticated: Boolean = false): Boolean =
    origin.secure() && target.secure() &&
        (!authenticated || target.queryParameterNames.none {
            it.equals("X-Plex-Token", true) || it.equals("api_key", true) || it.equals("access_token", true)
        }) &&
        ((target.host == origin.host && target.port == origin.port) ||
            (!authenticated && origin.googleVideo() && target.googleVideo()))

// spec: docs/specs/android-video.spec.md#transport
internal fun ignoredRange(range: String?, status: Int): Boolean =
    status in 200..299 && status != 206 && range != null && !range.startsWith("bytes=0-")

// spec: docs/specs/android-video.spec.md#transport
/** The restricted public and household media transport, shared by the player and HeadStart. */
internal fun transport(client: OkHttpClient, origin: HttpUrl, headers: Map<String, String>, agent: String?, iptv: Boolean = false, twitch: Boolean = false): DataSource.Factory {
    // Redirects are resolved before the next connection, even before its DNS lookup.
    val restricted = client.newBuilder().followRedirects(false).addInterceptor { chain ->
        val original = chain.request()
        var target = original.url
        for (hop in 0..MAX_REDIRECTS) {
            val allowed = when {
                iptv -> iptvTarget(origin, target)
                twitch -> headers.isEmpty() && twitchTarget(origin, target)
                else -> permitted(origin, target, headers.isNotEmpty())
            }
            if (!allowed) throw IOException("Unapproved media origin")
            val request = original.newBuilder().url(target)
            if (target.host == origin.host && target.port == origin.port) {
                for ((name, value) in headers) request.header(name, value)
            }
            val response = chain.proceed(request.build())
            // OkHttpDataSource would otherwise discard the entire prefix outside the read budget.
            if (ignoredRange(original.header("Range"), response.code)) {
                response.close()
                throw IOException("Media range unsupported")
            }
            if (!response.isRedirect) return@addInterceptor response
            if (headers.isNotEmpty()) {
                response.close()
                throw IOException("Unexpected server redirect")
            }
            val location = response.use { it.header("Location") }
            target = location?.let(target::resolve) ?: throw IOException("Invalid media redirect")
        }
        throw IOException("Too many media redirects")
    }.build()
    return OkHttpDataSource.Factory(restricted).also { source ->
        if (origin.googleVideo() && headers.isEmpty() && agent != null) source.setUserAgent(agent)
    }
}

private fun Uri.manifestMime(): String? {
    val path = path.orEmpty()
    return when {
        path.endsWith(".m3u8", true) || path.startsWith("/api/manifest/hls_") -> MimeTypes.APPLICATION_M3U8
        path.endsWith(".mpd", true) || path.startsWith("/api/manifest/dash/") -> MimeTypes.APPLICATION_MPD
        else -> null
    }
}

// spec: docs/specs/android-video.spec.md#disk-read-ahead
internal fun backgroundRate(playing: Boolean, height: Int, aheadMs: Long): Long {
    return when {
        !playing -> 12L
        height >= 2160 || aheadMs < 8_000 -> 1L
        aheadMs < 20_000 -> 6L
        else -> 12L
    } * MIB
}

/** Debt never carries over from a slow network interval or a completed download. */
internal class ReadPacer {
    private var previousBytes = 0L
    private var due = 0L

    fun delayMs(now: Long, bytes: Long, rate: Long): Long {
        val delta = (bytes - previousBytes).coerceIn(0, FRAGMENT)
        previousBytes = bytes
        due = maxOf(now, due) + delta * 1_000_000_000L / rate
        return ((due - now) / 1_000_000L).takeIf { it >= 20 } ?: 0L
    }
}

// spec: docs/specs/android-video.spec.md#disk-read-ahead
internal fun diskReserve(available: Long) = maxOf(MINIMUM_RESERVE, available / 10)

// spec: docs/specs/android-video.spec.md#disk-read-ahead
internal fun readAhead(retired: () -> Boolean = { false }, download: () -> Unit): Boolean = try {
    if (retired()) false else {
        download()
        !retired()
    }
} catch (_: CancellationException) {
    // Media3 can cancel the underlying Future before download() returns.
    false
} catch (_: IOException) {
    // Foreground playback can fetch missing ranges.
    false
} catch (_: InterruptedException) {
    Thread.currentThread().interrupt()
    false
}

/** Count only currently free bytes. Reclaiming another app's cache would defeat the reserve. */
private fun File.availableBytes(): Long = try {
    StatFs(absolutePath).availableBytes
} catch (_: IllegalArgumentException) {
    // Android can remove the cache directory while the session is active.
    0L
}

// spec: docs/specs/android-video.spec.md#disk-read-ahead
internal fun cacheCandidates(internal: File, removable: List<File>, free: (File) -> Long): List<File> =
    (listOf(internal) + removable).distinct().map { folder ->
        val available = free(folder)
        folder to available - diskReserve(available)
    }.filter { it.second >= STREAM_LIMIT * FRAGMENT }
        .sortedByDescending { it.second }.map { it.first }

/** Only the serial disk executor opens, replaces and releases the recording slot. */
@UnstableApi
private class PlaybackCache(
    private val folder: File,
    private val database: StandaloneDatabaseProvider,
    private val storage: SimpleCache,
    private val reserve: Long,
    private val recording: RecordingCache?,
) : Cache by storage {
    // Redirected endpoints can carry expiring query parameters. Do not persist them.
    override fun applyContentMetadataMutations(key: String, mutations: ContentMetadataMutations) {
        // A live playlist can change length between requests even at the same URL.
        if (key.startsWith(MANIFEST_PREFIX)) return
        storage.applyContentMetadataMutations(key, mutations.remove(ContentMetadata.KEY_REDIRECTED_URI))
    }

    @Volatile var available = true
        private set

    private fun cacheKey(uri: Uri): String {
        val key = recording?.resource(uri.toString()) ?: opaque(uri.toString())
        return if (uri.manifestMime() == null) key else MANIFEST_PREFIX + key
    }

    fun covers(uri: Uri, offset: Long = 0, size: Long = C.LENGTH_UNSET.toLong()): Boolean {
        val key = cacheKey(uri)
        val length = if (size >= 0) size else ContentMetadata.getContentLength(storage.getContentMetadata(key)) - offset
        return length > 0 && storage.isCached(key, offset, length)
    }

    fun contiguous(uri: Uri, position: Long) =
        storage.getCachedLength(cacheKey(uri), position, Long.MAX_VALUE)

    fun playlistEnd(manifest: HlsManifest, memory: Long): Long {
        val playlist = manifest.mediaPlaylist
        val master = manifest.multivariantPlaylist
        if (!playlist.hasEndTag || master.variants.size != 1 ||
            master.audios.any { it.url != null } || master.videos.any { it.url != null }) return memory
        fun present(part: HlsMediaPlaylist.Segment): Boolean =
            !part.hasGapTag && part.drmInitData == null && part.fullSegmentEncryptionKeyUri == null &&
                covers(UriUtil.resolveToUri(playlist.baseUri, part.url), part.byteRangeOffset, part.byteRangeLength)
        val parts = playlist.segments
        return segmentEnd(memory * 1000, parts.size, { parts[it].relativeStartTimeUs },
            { parts[it].durationUs }) {
            val part = parts[it]
            present(part) && part.initializationSegment?.let(::present) != false
        } / 1000
    }

    @Volatile private var checkedAt = android.os.SystemClock.elapsedRealtime()
    val responsive get() = available && android.os.SystemClock.elapsedRealtime() - checkedAt < 1500

    fun checkVolume() {
        if (available && !folder.isDirectory) available = false
        checkedAt = android.os.SystemClock.elapsedRealtime()
    }

    fun dispose() {
        try {
            storage.release()
            if (recording == null && folder.isDirectory) SimpleCache.delete(folder, database)
        } finally {
            database.close()
        }
    }

    /** Playback can bypass a miss. Downloads stop at the disk budget instead of evicting played bytes. */
    fun source(upstream: DataSource.Factory, downloading: Boolean, readOnly: Boolean = false): CacheDataSource.Factory {
        val sink = CacheDataSink.Factory().setCache(this).setFragmentSize(FRAGMENT)
        val factory = CacheDataSource.Factory()
            .setCache(this)
            .setCacheKeyFactory { spec -> cacheKey(spec.uri) }
            .setUpstreamDataSourceFactory(upstream)
            .setFlags(CacheDataSource.FLAG_IGNORE_CACHE_ON_ERROR)
        // A progressive player may hold an open-ended range for the entire session.
        // Only the independent full-file reader should lock that range for writing.
        if (readOnly) return factory.setCacheWriteDataSinkFactory(null)
        return factory.setCacheWriteDataSinkFactory {
            object : DataSink {
                private var output: DataSink? = null
                private var remaining = 0L

                override fun open(dataSpec: DataSpec) {
                    // Live playlists must be refreshed. They may also contain signed URLs.
                    if (dataSpec.uri.manifestMime() != null) return
                    val destination = sink.createDataSink()
                    output = destination
                    destination.open(dataSpec.buildUpon()
                        .setFlags(dataSpec.flags or DataSpec.FLAG_ALLOW_CACHE_FRAGMENTATION).build())
                }

                override fun write(buffer: ByteArray, offset: Int, length: Int) {
                    val destination = output ?: return
                    if (remaining < length) {
                        if (folder.availableBytes() < reserve + STREAM_LIMIT * FRAGMENT) {
                            close()
                            if (downloading) throw IOException("Read-ahead budget reached")
                            return
                        }
                        remaining = FRAGMENT
                    }
                    destination.write(buffer, offset, length)
                    remaining -= length
                }

                override fun close() {
                    val destination = output
                    output = null
                    remaining = 0
                    destination?.close()
                }
            }
        }
    }

    companion object {
        fun specimen(context: Context): PlaybackCache? =
            open(context, File(context.cacheDir, "vision-outage/" + java.util.UUID.randomUUID()), null)

        fun create(context: Context, recording: RecordingCache?): PlaybackCache? {
            val removable = try {
                context.externalCacheDirs.filterNotNull().filter {
                    Environment.getExternalStorageState(it) == Environment.MEDIA_MOUNTED &&
                        Environment.isExternalStorageRemovable(it) && !Environment.isExternalStorageEmulated(it) &&
                        it.canWrite()
                }
            } catch (_: RuntimeException) {
                emptyList()
            }
            val roots = (listOf(context.cacheDir) + removable).distinct()
            val slots = roots.flatMap { parent ->
                File(parent, "video-surface").listFiles()?.filter {
                    it.isDirectory && it.name.matches(SESSION_FOLDER)
                }.orEmpty()
            }
            if (slots.any { SimpleCache.isCacheFolderLocked(it) }) throw RetiringCache()
            val retained = slots.firstOrNull { it.name == recording?.folder }
            if (slots.any { it != retained }) {
                val database = StandaloneDatabaseProvider(context)
                try {
                    for (slot in slots) if (slot != retained) {
                        SimpleCache.delete(slot, database)
                        if (slot.exists()) return null
                    }
                } finally {
                    database.close()
                }
            }
            if (retained != null) return open(context, retained, recording)
            for (parent in cacheCandidates(context.cacheDir, removable, File::availableBytes)) {
                try {
                    val name = recording?.folder ?: java.util.UUID.randomUUID().toString()
                    open(context, File(File(parent, "video-surface"), name), recording)?.let { return it }
                } catch (_: IOException) {
                    // Try internal storage if a removable volume disappeared during setup.
                } catch (_: RuntimeException) {
                    // A volume can be revoked between discovery and initialization.
                }
            }
            return null
        }

        class RetiringCache : Exception()
        private val SESSION_FOLDER = Regex("vod-[A-Za-z0-9_-]{43}|[0-9a-f]{8}-(?:[0-9a-f]{4}-){3}[0-9a-f]{12}")

        private fun open(context: Context, folder: File, recording: RecordingCache?): PlaybackCache? {
            val root = folder.parentFile ?: return null
            if (!root.isDirectory && !root.mkdirs()) return null
            val database = StandaloneDatabaseProvider(context)
            var storage: SimpleCache? = null
            var opened = false
            try {
                val available = root.availableBytes()
                val retained = if (folder.isDirectory) folder.walkTopDown().filter { it.extension == "exo" }
                    .sumOf { it.length() } else 0L
                val reserve = diskReserve(available + retained)
                val budget = retained + (available - reserve).coerceAtLeast(0)
                if (budget < STREAM_LIMIT * FRAGMENT && retained == 0L) return null
                val cache = SimpleCache(folder, LeastRecentlyUsedCacheEvictor(budget), database)
                storage = cache
                cache.checkInitialization()
                opened = true
                return PlaybackCache(folder, database, cache, reserve, recording)
            } finally {
                if (!opened) {
                    storage?.release()
                    database.close()
                }
            }
        }
    }
}

// spec: docs/specs/android-video.spec.md#transport
/** One budget spans both resolution and media open for a single Play action. */
internal class RecordingRetries {
    private var used = 0
    private var refusals = 0
    val publicOnly get() = used == 3 && refusals >= 2

    fun nextDelay(jitterMs: Long, signedRefusal: Boolean = false): Long? {
        if (used == 3) return null
        if (signedRefusal) refusals++
        return (250L shl used++) + jitterMs
    }
}

// spec: docs/specs/android-video.spec.md#transport
internal class RecordingStartup(@Volatile private var pending: Boolean) {
    fun refused(status: Int?) = pending && (status == 403 || status == 410)

    fun ready() { pending = false }

    fun refresh(status: Int?): Boolean {
        if (!refused(status)) return false
        pending = false
        return true
    }
}

private fun Throwable.responseStatus(): Int? =
    generateSequence(this) { it.cause }.take(8)
        .filterIsInstance<HttpDataSource.InvalidResponseCodeException>().firstOrNull()?.responseCode

/** A rejected signed URL needs a new public plan. Do not spend the startup budget repeating it. */
@UnstableApi
private class RecordingLoads(
    private val startup: RecordingStartup,
    private val ready: () -> Boolean
) : DefaultLoadErrorHandlingPolicy() {
    // Media3 can capture this limit when opening the file, before the first ready event.
    override fun getMinimumLoadableRetryCount(dataType: Int): Int = RECOVERY_ATTEMPTS

    override fun getRetryDelayMsFor(loadErrorInfo: LoadErrorInfo): Long {
        val error = loadErrorInfo.exception
        val status = error.responseStatus()
        if (startup.refused(status)) return C.TIME_UNSET
        if (ready()) recoveryDelay(error, status, loadErrorInfo.errorCount)?.let { return it }
        if (loadErrorInfo.errorCount > super.getMinimumLoadableRetryCount(loadErrorInfo.mediaLoadData.dataType)) {
            return C.TIME_UNSET
        }
        return super.getRetryDelayMsFor(loadErrorInfo)
    }
}

// spec: docs/specs/android-video.spec.md#lifetime-and-playback
/** Only idle sample blocks cross player lifetimes. The main thread owns the single spare slot. */
@UnstableApi
internal class RecordingBuffers {
    private var spare: DefaultAllocator? = null

    fun take(): DefaultAllocator {
        val ready = spare
        spare = null
        return ready ?: DefaultAllocator(false, C.DEFAULT_BUFFER_SEGMENT_SIZE)
    }

    fun recycle(allocator: DefaultAllocator) {
        if (allocator.totalBytesAllocated != 0) return
        allocator.setTargetBufferSize(2 * MIB)
        allocator.trim()
        spare = allocator
    }

    fun clear() { spare = null }
}

/** The Android surface host. The activity calls on the main thread and supplies validated plans. */
// spec: docs/specs/android-video.spec.md#lifetime-and-playback
@UnstableApi
class VideoSurface(
    activity: Activity,
    private val surface: SurfaceView,
    private val refreshRecording: ((Boolean) -> Unit)?,
    private val viewer: Long,
    private val provider: String,
    private val recordingId: String,
    private val specimenSource: DataSource.Factory? = null,
    private val alternative: ((String, Boolean) -> String?)? = null,
    private val onState: (String) -> Unit,
) {
    internal var recordingBuffers: RecordingBuffers? = null
    private val startup = RecordingStartup(refreshRecording != null)
    private val context = activity.applicationContext
    private val main = Handler(Looper.getMainLooper())
    private var current: Session? = null
    private var released = false
    private var subtitles: SubtitleView? = null
    private val dialogue = DialogueClock()

    private val highlight = object : Runnable {
        override fun run() {
            if (!dialogue.active) return
            dialogue.frame(positionMs)?.let { subtitles?.setCues(it) }
            main.postDelayed(this, 40)
        }
    }

    val positionMs get() = current?.player?.currentPosition?.coerceAtLeast(0) ?: 0L
    val seekable get() = current?.player?.isCurrentMediaItemSeekable == true && durationMs > 0
    val durationMs get() = current?.player?.duration?.coerceAtLeast(0) ?: 0L
    val bufferedMs: Long get() {
        val session = current ?: return 0L
        if (session.complete && durationMs > 0) return durationMs
        return session.bufferedEnd()
    }
    // spec: docs/specs/live-tv.spec.md#playback
    internal val twitchSwitches get() = current?.switches ?: 0
    internal val videoFormat get() = current?.player?.videoFormat
    internal val audioFormat get() = current?.player?.audioFormat
    internal val inferredRate get() = current?.cadence?.rate ?: 0

    fun mutePreview(value: Boolean) { current?.player?.volume = if (value) 0f else 1f }

    // screen: docs/screens/youtube-playback-controls.screen.md#android-tv
    fun mutePromotion(muted: Boolean) {
        val session = current ?: return
        val saved = session.beforePromotion
        if (muted && saved == null) {
            session.beforePromotion = session.player.volume
            session.player.volume = 0f
        } else if (!muted && saved != null) {
            session.player.volume = saved
            session.beforePromotion = null
        }
    }
    val autoplay get() = current?.player?.playWhenReady == true
    val playing get() = current?.player?.isPlaying == true

    // spec: docs/specs/android-video.spec.md#transport
    fun open(videoUrl: String, audioUrl: String?, headers: Map<String, String>, startMs: Long, agent: String? = null, broadcast: Boolean = false) {
        if (released) return
        stop()
        val video = videoUrl.toHttpUrlOrNull()
        val audio = audioUrl?.toHttpUrlOrNull()
        val iptv = provider == "iptv" && headers.isEmpty() && audioUrl == null
        if (video == null || !(if (iptv) iptvTarget(video, video) else video.secure()) ||
            (audioUrl != null && (audio == null || !permitted(video, audio)))) {
            onState("failed")
            return
        }
        val properties = try {
            headers.toHeaders().newBuilder().removeAll("Host").removeAll("Range").build().toMap()
        } catch (_: IllegalArgumentException) {
            onState("failed")
            return
        }
        val session = Session(startMs.coerceAtLeast(0), broadcast)
        current = session
        val inputs = listOfNotNull(video, audio)
        var opened = false
        fun start(cache: PlaybackCache?) {
            if (session !== current) {
                if (cache != null) disk.execute { cache.dispose() }
            } else if (opened) {
                if (cache != null) session.attach(cache)
            } else {
                opened = true
                try {
                    session.start(inputs, properties, cache, agent)
                } catch (_: IllegalArgumentException) {
                    stop()
                    onState("failed")
                }
            }
        }
        val fallback = Runnable { start(null) }
        fun prepare(attempt: Int) {
            if (session.retired) return
            val cache = try {
                val slot = if (broadcast || recordingId.isEmpty()) null
                    else RecordingCache(viewer, provider, recordingId, properties)
                if (DEVELOPMENT && specimenSource != null) PlaybackCache.specimen(context)
                else PlaybackCache.create(context, slot)
            } catch (_: PlaybackCache.Companion.RetiringCache) {
                // Leave the executor free to run disposal. A stuck writer cannot block foreground playback.
                disk.schedule({ prepare(attempt + 1) }, if (attempt < 50) 40L else 1000L, TimeUnit.MILLISECONDS)
                return
            } catch (_: IOException) {
                null
            } catch (_: RuntimeException) {
                null
            }
            main.post {
                main.removeCallbacks(fallback)
                start(cache)
            }
        }
        main.postDelayed(fallback, 350)
        disk.execute { prepare(0) }
        onState("buffering")
    }

    // spec: docs/specs/android-video.spec.md#seek-previews
    fun preview(position: Long, valid: () -> Boolean, publish: (android.graphics.Bitmap) -> Unit) {
        val session = current ?: return
        val make = session.previewSource ?: return
        session.frames.execute {
            fun wanted() = !session.retired && valid()
            if (!wanted()) return@execute
            val source = session.retriever ?: make().also { session.retriever = it }
            val image = source.frame(position, ::wanted) ?: return@execute
            main.post {
                if (session === current && valid()) publish(image) else image.recycle()
            }
        }
    }

    fun toggle() {
        current?.player?.let { it.playWhenReady = !it.playWhenReady }
    }

    fun seekTo(ms: Long) {
        val session = current ?: return
        if (live) {
            val edge = seekRangeMs
            if (edge <= 0) return
            if (ms >= edge) session.player.seekToDefaultPosition()
            else session.player.seekTo(ms.coerceAtLeast(0))
            return
        }
        session.resetCoverage()
        session.startPosition = ms.coerceAtLeast(0)
        if (session.player.mediaItemCount > 0) session.player.seekTo(session.startPosition)
    }

    fun speed(value: Float) {
        if (!value.isFinite() || value <= 0f || value > MAX_SPEED) return
        current?.player?.setPlaybackSpeed(value)
    }

    // spec: docs/specs/android-video.spec.md#transport
    fun cancelText() { current?.textCalls?.cancel() }

    fun textFetcher(): ((String, String) -> ByteArray)? = current?.textFetcher

    fun bindSubtitles(view: SubtitleView?) {
        if (released) return
        subtitles?.setCues(emptyList())
        subtitles = view
        view?.setCues(current?.player?.currentCues?.cues.orEmpty().filter { it.text != null && it.bitmap == null })
    }

    val live get() = current?.let { it.broadcast || it.player.isCurrentMediaItemLive } == true
    private val window = androidx.media3.common.Timeline.Window()
    val seekRangeMs: Long get() {
        if (!live) return durationMs
        val player = current?.player ?: return 0L
        val timeline = player.currentTimeline
        if (timeline.isEmpty || !player.isCurrentMediaItemSeekable) return 0L
        val edge = timeline.getWindow(player.currentMediaItemIndex, window).defaultPositionMs
        return edge.coerceIn(0L, durationMs)
    }
    val liveOffsetMs: Long get() {
        val edge = seekRangeMs
        return if (edge > 0) (edge - positionMs).coerceAtLeast(0)
            else (current?.player?.currentLiveOffset ?: 0L).coerceAtLeast(0)
    }
    val behind get() = live && liveOffsetMs > (if (seekRangeMs > 0) 4000L else 30000L)
    fun jumpLive() {
        if (live) current?.player?.let { it.seekToDefaultPosition(); it.play() }
    }

    val manualVideo get() = current?.player?.trackSelectionParameters?.overrides?.values
        ?.firstOrNull { it.type == C.TRACK_TYPE_VIDEO }
    val ratePercent get() = ((current?.player?.playbackParameters?.speed ?: 1f) * 100).roundToInt()

    /** Keep the actual group so an adaptive refresh cannot retarget an old index. */
    class Choice(val format: androidx.media3.common.Format, val selected: Boolean,
                 val override: TrackSelectionOverride)

    /** Preserve source order including unsupported tracks. Never reuse a renderer group index. */
    // spec: docs/specs/android-video.spec.md#remembered-playback-choices
    internal fun audioSelection(preferred: Choice? = null): Pair<Int, Int>? {
        val groups = current?.player?.currentTracks?.groups?.filter { it.type == C.TRACK_TYPE_AUDIO } ?: return null
        val selected = groups.flatMap { group -> List(group.length) { index ->
            if (preferred == null) group.isTrackSelected(index)
            else preferred.override.mediaTrackGroup == group.mediaTrackGroup && index in preferred.override.trackIndices
        } }
        return selected.indices.singleOrNull { selected[it] }?.let { it to selected.size }
    }

    internal fun remuxSupported(): Boolean {
        val audio = choices(C.TRACK_TYPE_AUDIO).firstOrNull { it.selected }?.format?.sampleMimeType
        val video = choices(C.TRACK_TYPE_VIDEO).firstOrNull { it.selected }?.format?.sampleMimeType
        return transportStreamCompatible(video, audio)
    }

    internal fun hasSelected(type: Int) = current?.player?.currentTracks?.isTypeSelected(type) == true

    fun choices(type: Int): List<Choice> {
        val player = current?.player ?: return emptyList()
        if (type != C.TRACK_TYPE_AUDIO && type != C.TRACK_TYPE_TEXT && type != C.TRACK_TYPE_VIDEO) return emptyList()
        return player.currentTracks.groups.filter { it.type == type }.flatMap { group ->
            (0 until group.length).mapNotNull { index ->
                val format = group.getTrackFormat(index)
                if (!group.isTrackSupported(index) ||
                    (type == C.TRACK_TYPE_TEXT && !textSubtitle(format.sampleMimeType, format.codecs))) null
                else Choice(format, group.isTrackSelected(index), TrackSelectionOverride(group.mediaTrackGroup, index))
            }
        }
    }

    fun choose(type: Int, choice: Choice?): Boolean {
        val player = current?.player ?: return false
        if (choice == null && type != C.TRACK_TYPE_TEXT && type != C.TRACK_TYPE_VIDEO) return false
        if (choice != null && choices(type).none { it.override == choice.override }) return false
        val selection = player.trackSelectionParameters.buildUpon()
            .clearOverridesOfType(type).setTrackTypeDisabled(type, type == C.TRACK_TYPE_TEXT && choice == null)
        if (choice != null) selection.setOverrideForType(choice.override)
        if (type == C.TRACK_TYPE_TEXT) {
            main.removeCallbacks(highlight)
            dialogue.clear()
            subtitles?.setCues(emptyList())
        }
        player.trackSelectionParameters = selection.build()
        return true
    }

    fun release() {
        released = true
        stop()
        subtitles = null
    }

    // Stop network work before the library worker changes the server delivery session.
    internal fun suspendSource() = stop()

    private fun stop() {
        val session = current
        current = null
        session?.dispose()
        main.removeCallbacks(highlight)
        dialogue.clear()
        subtitles?.setCues(emptyList())
    }

    // spec: docs/specs/android-video.spec.md#lifetime-and-playback
    private inner class Session(var startPosition: Long, val broadcast: Boolean) : Player.Listener {
        var beforePromotion: Float? = null
        private val trace = if (DEVELOPMENT && context.applicationInfo.flags and android.content.pm.ApplicationInfo.FLAG_DEBUGGABLE != 0)
            PlaybackTrace(android.os.SystemClock.elapsedRealtime()) else null
        private val blocks = if (broadcast) null else recordingBuffers?.take()
        var player = buildPlayer()
            private set

        private fun buildPlayer() = ExoPlayer.Builder(context)
            .setLoadControl(DefaultLoadControl.Builder()
                .apply { blocks?.let(::setAllocator) }
                .setBufferDurationsMsForStreaming(bufferWindow(broadcast), bufferWindow(broadcast),
                    DefaultLoadControl.DEFAULT_BUFFER_FOR_PLAYBACK_MS,
                    DefaultLoadControl.DEFAULT_BUFFER_FOR_PLAYBACK_AFTER_REBUFFER_MS)
                .setTargetBufferBytes(sampleTarget(Runtime.getRuntime().maxMemory(), broadcast))
                .setPrioritizeTimeOverSizeThresholdsForStreaming(false)
                .build())
            .setAudioAttributes(AudioAttributes.DEFAULT, true)
            .setHandleAudioBecomingNoisy(true)
            .build()
        val cadence = if (provider == "iptv") StreamCadence() else null
        private val mediaCalls = PlaybackCalls()
        private val client = OkHttpClient.Builder().eventListener(mediaCalls).build()
        private val frame = surface.parent as? View
        private val resize = View.OnLayoutChangeListener { _, _, _, _, _, _, _, _, _ ->
            if (current === this) fitSurface(player.videoSize)
        }
        @Volatile var retired = false
            private set
        private val downloads = mutableListOf<Downloader>()
        val frames = Executors.newSingleThreadExecutor()
        var retriever: PreviewFrames? = null
        var previewSource: (() -> PreviewFrames)? = null
        private val helpers = mutableListOf<DownloadHelper>()
        private val workers = object : ThreadPoolExecutor(
            STREAM_LIMIT, STREAM_LIMIT, 0L, TimeUnit.SECONDS, LinkedBlockingQueue()
        ) {
            override fun terminated() {
                // A slow or cancelling transport must not block the next session's disk setup.
                frames.execute {
                    try { retriever?.close() } finally {
                        disk.execute {
                            client.closePlayback()
                            cache?.dispose()
                        }
                    }
                }
                frames.shutdown()
            }
        }
        @Volatile private var rate = backgroundRate(true, 0, 0)
        @Volatile private var stalled = true
        private val sample = object : Runnable {
            override fun run() {
                if (current !== this@Session) return
                rate = backgroundRate(player.isPlaying, player.videoSize.height, player.bufferedPosition - player.currentPosition)
                cache?.let { measureCoverage(it) }
                main.postDelayed(this, 500)
            }
        }
        private var scanning = false
        private var generation = 0L
        private var anchor = 0L
        private var frontier = 0L

        fun resetCoverage() {
            generation++
            frontier = 0
        }

        fun bufferedEnd(): Long {
            val memory = player.bufferedPosition.coerceAtLeast(0)
            return if (memory >= anchor && cache?.available == true) maxOf(memory, frontier) else memory
        }

        private fun measureCoverage(storage: PlaybackCache) {
            if (scanning || !storage.available) return
            val memory = player.bufferedPosition.coerceAtLeast(0)
            val duration = player.duration
            val manifest = player.currentManifest as? HlsManifest
            val version = generation
            scanning = true
            disk.execute {
                if (retired) return@execute
                storage.checkVolume()
                val end = when {
                    !storage.available || complete || duration <= memory -> memory
                    manifest != null && streams.size == 1 -> storage.playlistEnd(manifest, memory)
                    else -> streams.minOfOrNull { it.coveredEnd(storage, memory, duration) } ?: memory
                }
                main.post {
                    scanning = false
                    if (current === this && version == generation && player.currentManifest === manifest) {
                        anchor = memory
                        frontier = end.coerceAtMost(duration)
                    }
                }
            }
        }

        private val completed = AtomicInteger()
        @Volatile private var cache: PlaybackCache? = null
        fun attach(storage: PlaybackCache) {
            cache = storage
            if (started) streams.forEach { prefetch(storage, it) }
        }
        private var streams = emptyList<Stream>()
        @Volatile private var started = false
        val complete get() = streams.isNotEmpty() && completed.get() == streams.size && cache?.available == true

        init {
            frame?.addOnLayoutChangeListener(resize)
            player.setVideoSurfaceView(surface)
            player.trackSelectionParameters = player.trackSelectionParameters.buildUpon()
                .setTrackTypeDisabled(C.TRACK_TYPE_TEXT, true).build()
            cadence?.let { samples ->
                player.setVideoFrameMetadataListener { timeUs, _, format, _ ->
                    samples.observe(timeUs, format.frameRate)
                }
            }
            player.addListener(this)
            player.playWhenReady = true
        }

        val textCalls = PlaybackCalls()
        @Volatile private var textClosed = false
        var textFetcher: ((String, String) -> ByteArray)? = null
            private set

        fun start(inputs: List<HttpUrl>, headers: Map<String, String>, storage: PlaybackCache?, agent: String?) {
            cache = storage
            val upstream = if (DEVELOPMENT && specimenSource != null) specimenSource
                else transport(client, inputs.first(), headers, agent, provider == "iptv" && headers.isEmpty(), provider == "twitch")
            if (headers.isNotEmpty()) {
                val bounded = client.newBuilder().eventListener(textCalls).readTimeout(35, TimeUnit.SECONDS).callTimeout(40, TimeUnit.SECONDS).build()
                val text = transport(bounded, inputs.first(), headers, null)
                textFetcher = { address, format ->
                    if (textClosed) byteArrayOf() else try {
                        val spec = DataSpec(Uri.parse(address))
                        androidx.media3.datasource.DataSourceInputStream(text.createDataSource(), spec).use {
                            when {
                                format == "vtt" && address.endsWith("/Stream.ass") -> AssReader(it).dialogue()
                                format == "vtt" -> readVtt(it)
                                fileMime(format) != null -> readTextBytes(it)
                                else -> byteArrayOf()
                            }
                        }
                    } catch (_: IOException) {
                        byteArrayOf()
                    } catch (_: IllegalArgumentException) {
                        byteArrayOf()
                    }
                }
            }
            streams = inputs.map { origin ->
                val uri = Uri.parse(origin.toString())
                val item = MediaItem.Builder().setUri(uri).setMimeType(uri.manifestMime()).build()
                val source = if (origin.googleVideo() && origin.encodedPath == "/videoplayback" &&
                    uri.manifestMime() == null && headers.isEmpty()) {
                    // spec: docs/specs/tv-prefetch.spec.md#opening-bytes
                    if (provider == "youtube" && !broadcast && recordingId.isNotEmpty()) DataSource.Factory {
                        RecordingRanges(HeadStartSource(upstream.createDataSource(), viewer, recordingId))
                    } else DataSource.Factory { RecordingRanges(upstream.createDataSource()) }
                } else upstream
                Stream(item, source)
            }
            val loads = RecordingLoads(startup) { started }
            val sources = streams.map {
                val direct = it.item.localConfiguration?.mimeType == null
                val cached = DataSource.Factory {
                    val storageNow = cache
                    if (storageNow == null || !storageNow.responsive && !broadcast) it.upstream.createDataSource()
                    else storageNow.source(it.upstream, downloading = false, readOnly = !broadcast).createDataSource()
                }
                val data = if (direct && !broadcast) it.observe(cached) else cached
                val library = if (direct && !broadcast) LibraryExtractors(headers.isNotEmpty()) else null
                it.extractors = library
                if (direct && !broadcast && it === streams.first()) {
                    val uri = inputs.first()
                    previewSource = { PreviewFrames(cached, Uri.parse(uri.toString()), library?.preview, trace) }
                }
                if (broadcast && provider != "iptv") HlsMediaSource.Factory(data).setPlaylistParserFactory(LivePlaylists(provider == "twitch")).createMediaSource(it.item)
                else if (library != null) DefaultMediaSourceFactory(
                    if (headers.isEmpty()) data else DataSource.Factory { LibraryWindow(data.createDataSource()) }, library
                )
                    .setLoadErrorHandlingPolicy(loads)
                    .setSubtitleParserFactory(StyledParsers()).createMediaSource(it.item)
                else DefaultMediaSourceFactory(data).setLoadErrorHandlingPolicy(loads)
                    .setSubtitleParserFactory(StyledParsers()).createMediaSource(it.item)
            }
            val source = if (sources.size == 1) sources.first() else MergingMediaSource(true, *sources.toTypedArray())
            if (broadcast) player.setMediaSource(source) else player.setMediaSource(source, startPosition)
            player.prepare()
        }

        private var recoveringWindow = false

        // spec: docs/specs/twitch.spec.md#playback
        var switches = 0
            private set
        private var marked = false
        private var nextProbe = 0L
        private var probe: Probe? = null

        private fun cancelAlternative() {
            val pending = probe ?: return
            probe = null
            main.removeCallbacks(pending)
            pending.candidate?.release()
        }

        override fun onPlayWhenReadyChanged(playWhenReady: Boolean, reason: Int) {
            if (!playWhenReady) cancelAlternative()
        }

        override fun onTimelineChanged(timeline: androidx.media3.common.Timeline, reason: Int) {
            if (alternative == null || current !== this || provider != "twitch" || !broadcast) return
            val media = (player.currentManifest as? HlsManifest)?.mediaPlaylist ?: return
            val ad = media.hasTwitchAd()
            if (marked == ad) return
            marked = ad
            cancelAlternative()
            val now = android.os.SystemClock.elapsedRealtime()
            if (!ad || now < nextProbe || !player.playWhenReady) return
            val origin = player.currentMediaItem?.localConfiguration?.uri?.toString()?.toHttpUrlOrNull() ?: return
            nextProbe = now + 60_000
            Probe(origin, false).begin()
        }

        /** Keep the active decoder and audio focus until the candidate has playable samples. */
        private inner class Probe(val origin: HttpUrl, val ios: Boolean) : Runnable {
            var candidate: ExoPlayer? = null
            private var deadline = 0L
            private fun active() = current === this@Session && probe === this && player.playWhenReady

            fun begin() {
                probe = this
                workers.execute {
                    val channel = origin.pathSegments.last().removeSuffix(".m3u8")
                    val url = alternative?.invoke(channel, ios)?.toHttpUrlOrNull()
                    val clean = url != null && !retired && twitchTarget(origin, url) &&
                        url.host == origin.host && url.encodedPath == origin.encodedPath &&
                        cleanBroadcast(Uri.parse(url.toString()), transport(
                            client.newBuilder().callTimeout(3, TimeUnit.SECONDS).build(),
                            url, emptyMap(), null, twitch = true))
                    main.post {
                        if (!active()) return@post
                        if (clean && url != null) prepare(url) else failed()
                    }
                }
            }

            private fun failed() {
                cancelAlternative()
                if (!ios) Probe(origin, true).begin()
            }

            private fun prepare(url: HttpUrl) {
                val upstream = if (DEVELOPMENT && specimenSource != null) specimenSource
                    else transport(client, url, emptyMap(), null, twitch = true)
                val data = DataSource.Factory {
                    (cache?.source(upstream, downloading = false) ?: upstream).createDataSource()
                }
                val item = MediaItem.Builder().setUri(url.toString())
                    .setLiveConfiguration(MediaItem.LiveConfiguration.Builder().setTargetOffsetMs(8000).build())
                    .build()
                val source = HlsMediaSource.Factory(data).setPlaylistParserFactory(LivePlaylists(true))
                    .createMediaSource(item)
                val pending = buildPlayer()
                candidate = pending
                pending.trackSelectionParameters = player.trackSelectionParameters
                pending.setMediaSource(source)
                pending.prepare()
                deadline = android.os.SystemClock.elapsedRealtime() + 10_000
                main.post(this)
            }

            override fun run() {
                if (!active()) return
                val pending = candidate ?: return
                val media = (pending.currentManifest as? HlsManifest)?.mediaPlaylist
                if (pending.playerError != null || android.os.SystemClock.elapsedRealtime() >= deadline ||
                    media?.cleanTwitchVideo() == false) return failed()
                if (pending.playbackState != Player.STATE_READY || media == null ||
                    pending.audioFormat == null || pending.videoFormat == null || pending.totalBufferedDuration < 3000) {
                    main.postDelayed(this, 100)
                    return
                }
                probe = null
                val previous = player
                previous.removeListener(this@Session)
                previous.clearVideoSurfaceView(surface)
                pending.volume = previous.volume
                previous.release()
                player = pending
                switches++
                marked = false
                pending.setVideoSurfaceView(surface)
                pending.addListener(this@Session)
                pending.play()
                fitSurface(pending.videoSize)
                if (stalled || pending.playbackState != Player.STATE_READY) onPlaybackStateChanged(pending.playbackState)
            }
        }

        override fun onPlaybackStateChanged(state: Int) {
            if (current !== this) return
            stalled = state == Player.STATE_BUFFERING
            when (state) {
                Player.STATE_IDLE -> Unit // Failure arrives separately through onPlayerError.
                Player.STATE_BUFFERING -> {
                    trace?.buffering()
                    onState("buffering")
                }
                Player.STATE_READY -> {
                    recoveringWindow = false
                    startup.ready()
                    trace?.ready(android.os.SystemClock.elapsedRealtime())
                    // The host may reject a stream with missing audio and immediately replace it.
                    onState("ready")
                    if (current === this && !started && !broadcast && !player.isCurrentMediaItemLive) {
                        started = true
                        sample.run()
                        cache?.let { storage -> streams.forEach { prefetch(storage, it) } }
                    }
                }
                Player.STATE_ENDED -> onState("ended")
            }
        }

        override fun onPlayerError(error: PlaybackException) {
            if (current !== this) return
            // spec: docs/specs/android-video.spec.md#transport
            if (provider == "twitch" && !recoveringWindow &&
                error.errorCode == PlaybackException.ERROR_CODE_BEHIND_LIVE_WINDOW) {
                recoveringWindow = true
                player.seekToDefaultPosition()
                player.prepare()
                return
            }
            val play = player.playWhenReady
            stop()
            if (refreshRecording != null && startup.refresh(error.responseStatus())) {
                refreshRecording.invoke(play)
                return
            }
            onState(if (incompatibleStream(error.errorCode)) "unsupported" else "failed")
        }

        override fun onPositionDiscontinuity(oldPosition: Player.PositionInfo, newPosition: Player.PositionInfo, reason: Int) {
            if (current !== this || reason != Player.DISCONTINUITY_REASON_SEEK) return
            main.removeCallbacks(highlight)
            dialogue.clear()
            subtitles?.setCues(emptyList())
        }

        override fun onRenderedFirstFrame() {
            if (current === this) trace?.picture(android.os.SystemClock.elapsedRealtime())
        }

        private var observedCues = 0

        override fun onCues(cueGroup: CueGroup) {
            if (current !== this) return
            val text = cueGroup.cues.filter { it.text != null && it.bitmap == null }
            dialogue.receive(text, if (cueGroup.presentationTimeUs >= 0) cueGroup.presentationTimeUs / 1000 else positionMs)
            main.removeCallbacks(highlight)
            if (dialogue.active) highlight.run() else subtitles?.setCues(text)
            if (DEVELOPMENT && observedCues < 4 && text.isNotEmpty() &&
                context.applicationInfo.flags and android.content.pm.ApplicationInfo.FLAG_DEBUGGABLE != 0) {
                observedCues++
                val spans = text.mapNotNull { it.text as? android.text.Spanned }
                    .flatMap { it.getSpans(0, it.length, android.text.style.CharacterStyle::class.java).toList() }
                val fonts = spans.count { it is android.text.style.TypefaceSpan }
                val colors = spans.count { it is android.text.style.ForegroundColorSpan }
                trace?.spans(text.size, fonts, colors)
            }
        }

        override fun onVideoSizeChanged(videoSize: VideoSize) {
            if (current === this) fitSurface(videoSize)
        }

        // spec: docs/specs/android-video.spec.md#transport
        private fun fitSurface(video: VideoSize) {
            val host = frame ?: return
            val (w, h) = fitVideo(host.width, host.height, video.width, video.height, video.pixelWidthHeightRatio)
                ?: return
            val params = surface.layoutParams
            if (params.width != w || params.height != h) {
                params.width = w
                params.height = h
                surface.layoutParams = params
            }
        }

        // spec: docs/specs/android-video.spec.md#disk-read-ahead
        private fun prefetch(storage: PlaybackCache, stream: Stream) {
            val config = stream.item.localConfiguration ?: return
            if (config.mimeType == null) {
                download(storage, stream, null)
                return
            }
            val helper = DownloadHelper.Factory()
                .setRenderersFactory(DefaultRenderersFactory(context))
                .setTrackSelectionParameters(player.trackSelectionParameters)
                .setDataSourceFactory(stream.upstream).create(stream.item)
            helpers.add(helper)
            helper.prepare(object : DownloadHelper.Callback {
                override fun onPrepared(helper: DownloadHelper, available: Boolean) {
                    if (current !== this@Session) return
                    val request = try {
                        helper.getDownloadRequest(null)
                    } catch (_: IllegalStateException) {
                        return
                    } finally {
                        helpers.remove(helper)
                        helper.release()
                    }
                    download(storage, stream, request)
                }

                override fun onPrepareError(helper: DownloadHelper, error: IOException) {
                    if (helpers.remove(helper)) helper.release()
                }
            })
        }

        private fun download(storage: PlaybackCache, stream: Stream, request: DownloadRequest?) {
            val source = storage.source(stream.upstream, true)
            val executor = Executor { it.run() }
            val resumeUs = player.currentPosition.coerceAtLeast(0) * 1000
            val passes = when {
                request == null -> emptyList()
                stream.item.localConfiguration?.mimeType == MimeTypes.APPLICATION_M3U8 && resumeUs > 0 -> {
                    val item = request.toMediaItem()
                    listOf(
                        HlsDownloader.Factory(source).setExecutor(executor).setStartPositionUs(resumeUs).create(item),
                        HlsDownloader.Factory(source).setExecutor(executor).setDurationUs(resumeUs).create(item)
                    )
                }
                else -> listOf(DefaultDownloaderFactory(source, executor).createDownloader(request))
            }
            downloads.addAll(passes)
            workers.execute {
                android.os.Process.setThreadPriority(android.os.Process.THREAD_PRIORITY_BACKGROUND)
                val pacer = ReadPacer()
                fun pace(bytes: Long) {
                    while (stalled && !retired) Thread.sleep(100)
                    if (retired) throw InterruptedException()
                    val delay = pacer.delayMs(System.nanoTime(), bytes, rate)
                    if (delay > 0) Thread.sleep(delay)
                }
                val finished = readAhead({ retired }) {
                    if (passes.isNotEmpty()) {
                        for (pass in passes) {
                            recoverRead({ retired }, Thread::sleep, { it.responseStatus() }) {
                                pass.download { _, bytes, _ -> pace(bytes) }
                            }
                        }
                    } else {
                        // Media3 1.11.1 ProgressiveDownloader assumes a task exists even if cancelled
                        // before its first iteration. Own the synchronous writer on this worker instead.
                        val uri = stream.item.localConfiguration?.uri ?: throw IOException("Missing media")
                        recoverRead({ retired }, Thread::sleep, { it.responseStatus() }) {
                            val start = stream.offset
                            fun fill(position: Long, length: Long) {
                                val spec = DataSpec.Builder().setUri(uri).setPosition(position).setLength(length).build()
                                CacheWriter(source.createDataSourceForDownloading(), spec, null) { _, bytes, _ ->
                                    pace(bytes)
                                }.cache()
                            }
                            fill(start, C.LENGTH_UNSET.toLong())
                            if (start > 0 && !retired) fill(0, start)
                            if (!storage.covers(uri)) throw IOException("Incomplete cache")
                        }
                    }
                }
                // An adaptive download can choose a different rendition.
                if (finished && passes.isEmpty()) completed.incrementAndGet()
            }
        }

        fun dispose() {
            retired = true
            cancelAlternative()
            main.removeCallbacks(sample)
            frame?.removeOnLayoutChangeListener(resize)
            trace?.let {
                val counters = player.videoDecoderCounters
                counters?.ensureUpdated()
                it.finish(android.os.SystemClock.elapsedRealtime(), player.videoSize.width, player.videoSize.height,
                    counters?.renderedOutputBufferCount ?: -1, counters?.droppedBufferCount ?: -1,
                    counters?.maxConsecutiveDroppedBufferCount ?: -1)
            }
            player.removeListener(this)
            helpers.forEach { it.release() }
            downloads.forEach { it.cancel() }
            textClosed = true
            textCalls.cancel(retire = true)
            mediaCalls.cancel(retire = true)
            player.release()
            blocks?.let { recordingBuffers?.recycle(it) }
            workers.shutdownNow()
        }
    }

    private class Stream(val item: MediaItem, val upstream: DataSource.Factory) {
        var extractors: LibraryExtractors? = null
        fun coveredEnd(storage: PlaybackCache, memory: Long, duration: Long): Long {
            val uri = item.localConfiguration?.uri ?: return memory
            if (storage.covers(uri)) return duration
            val index = extractors?.index ?: return memory
            return indexedEnd(memory, duration, { time ->
                val point = index.getSeekPoints(time * 1000).first
                MediaBoundary(point.timeUs / 1000, point.position)
            }) { position -> storage.contiguous(uri, position) }
        }

        @Volatile var offset = 0L

        /** Observe only the foreground extractor. Artwork and preview seeks use the original factory. */
        fun observe(factory: DataSource.Factory) = DataSource.Factory {
            val input = factory.createDataSource()
            object : DataSource by input {
                override fun open(dataSpec: DataSpec): Long {
                    val length = input.open(dataSpec)
                    if (length != 0L) offset = dataSpec.position
                    return length
                }
            }
        }
    }

    companion object {
        private val disk = Executors.newSingleThreadScheduledExecutor()
    }
}

private val textFormats = setOf(
    MimeTypes.TEXT_VTT, MimeTypes.APPLICATION_MP4VTT, MimeTypes.APPLICATION_SUBRIP,
    MimeTypes.TEXT_SSA, MimeTypes.APPLICATION_TTML, MimeTypes.APPLICATION_TX3G,
    MimeTypes.APPLICATION_CEA608, MimeTypes.APPLICATION_MP4CEA608, MimeTypes.APPLICATION_CEA708,
)

// spec: docs/specs/android-video.spec.md#transport
@UnstableApi
internal fun textSubtitle(sampleMimeType: String?, codecs: String?): Boolean {
    // Extractors save the original type alone. HLS and DASH can append a space and codec.
    val original = if (sampleMimeType == MimeTypes.APPLICATION_MEDIA3_CUES) {
        codecs?.substringBefore(' ')
    } else sampleMimeType
    return original in textFormats
}

// spec: docs/specs/android-video.spec.md#transport
internal fun fitVideo(frameWidth: Int, frameHeight: Int, width: Int, height: Int, pixelRatio: Float): Pair<Int, Int>? {
    if (frameWidth <= 0 || frameHeight <= 0 || width <= 0 || height <= 0) return null
    val aspect = width * pixelRatio / height
    if (!aspect.isFinite() || aspect <= 0) return null
    return (frameHeight * aspect).roundToInt().coerceIn(1, frameWidth) to
        (frameWidth / aspect).roundToInt().coerceIn(1, frameHeight)
}

// spec: docs/specs/android-video.spec.md#lifetime-and-playback
internal fun OkHttpClient.closePlayback() {
    dispatcher.executorService.shutdown()
    connectionPool.evictAll()
}

// spec: docs/specs/android-video.spec.md#lifetime-and-playback
/** Media3 keeps reading after OkHttp's asynchronous response callback leaves the dispatcher. */
internal class PlaybackCalls : EventListener() {
    private val active = mutableSetOf<Call>()
    private var retired = false

    override fun callStart(call: Call) {
        val reject = synchronized(active) {
            if (!retired) active.add(call)
            retired
        }
        if (reject) call.cancel()
    }

    override fun callEnd(call: Call) {
        synchronized(active) { active.remove(call) }
    }

    override fun callFailed(call: Call, ioe: IOException) = callEnd(call)

    fun cancel(retire: Boolean = false) {
        val pending = synchronized(active) {
            if (retire) retired = true
            active.toList().also { active.clear() }
        }
        // Cancellation can call back into OkHttp. Never hold the registry lock across it.
        pending.forEach(Call::cancel)
    }
}

// screen: docs/screens/youtube-playback-controls.screen.md#android-tv
internal fun audioName(codec: String?, mime: String?): String? = when (codec) {
    "mp4a.40.5", "mp4a.40.29" -> "HE-AAC"
    "mp4a.40.2" -> "AAC"
    else -> when (mime) {
        "audio/mp4a-latm" -> "AAC"
        "audio/ac3" -> "Dolby Digital"
        "audio/eac3", "audio/eac3-joc" -> "Dolby Digital Plus"
        "audio/true-hd" -> "Dolby TrueHD"
        "audio/vnd.dts" -> "DTS"
        "audio/vnd.dts.hd" -> "DTS-HD"
        "audio/opus" -> "Opus"
        "audio/flac" -> "FLAC"
        else -> null
    }
}
