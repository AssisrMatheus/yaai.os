package os.yaai.tv

import androidx.media3.common.text.Cue
import androidx.media3.extractor.text.Subtitle
import androidx.media3.common.Format
import androidx.media3.common.MimeTypes
import androidx.media3.ui.SubtitleView
import java.util.concurrent.Executor
import org.json.JSONArray

// spec: docs/specs/android-video.spec.md#transport
@androidx.annotation.OptIn(androidx.media3.common.util.UnstableApi::class)
internal class RecordingCaptions(
    private val view: SubtitleView,
    private val resolver: Executor,
    tracks: JSONArray,
    private val fetch: (Int) -> ByteArray,
    private val feedback: (Int) -> Unit,
    private val cancel: () -> Unit = {},
    private val onLoaded: () -> Unit = {}
) {
    private var current: CaptionCursor? = null
    @Volatile private var generation = 0L
    var selected = 0
        private set
    val labels = listOf(view.context.getString(R.string.track_off)) + List(tracks.length()) { i ->
        val row = tracks.getJSONObject(i)
        val name = row.getString("name")
        val auto = view.context.getString(R.string.track_auto)
        if (row.getBoolean("automatic") && !name.contains(auto, ignoreCase = true) && !name.contains("auto-", ignoreCase = true)) "${name}\u2003$auto" else name
    }
    private val formats = List(tracks.length()) { i -> tracks.getJSONObject(i).optString("format", "vtt") }
    val languages = List(tracks.length()) { i ->
        val row = tracks.getJSONObject(i)
        SubtitleLanguage(row.getString("language"), row.getBoolean("automatic"))
    }
    // spec: docs/specs/android-video.spec.md#remembered-playback-choices
    val identities = List(tracks.length()) { i ->
        val row = tracks.getJSONObject(i)
        val identity = fileIdentity(row.optString("language"), row.optString("name"),
            row.optBoolean("forced"), row.optBoolean("hearingImpaired"))
        identity.copy(automatic = row.optBoolean("automatic"))
    }

    fun chooseDefault(language: String, device: java.util.Locale) {
        preferredSubtitle(languages, language, device)?.let { choose(it + 1) }
    }

    val enabled get() = current != null

    private var notice: android.widget.Toast? = null
    private val loading = Runnable {
        notice = android.widget.Toast.makeText(view.context, R.string.track_loading, android.widget.Toast.LENGTH_SHORT)
        notice?.show()
    }

    private fun finishLoading() {
        view.removeCallbacks(loading)
        notice?.cancel()
        notice = null
    }

    fun choose(index: Int, committed: ((TrackIdentity?) -> Unit)? = null) {
        finishLoading()
        val ticket = ++generation
        cancel()
        if (index == 0) {
            current = null
            selected = 0
            view.setCues(emptyList())
            committed?.invoke(null)
            return
        }
        view.postDelayed(loading, 450L)
        resolver.execute {
            if (ticket != generation) return@execute
            val data = fetch(index - 1)
            if (ticket != generation) return@execute
            val result = try {
                val mime = fileMime(formats[index - 1])
                if (data.isEmpty() || mime == null) null else StyledParsers()
                    .create(Format.Builder().setSampleMimeType(mime).build())
                    .parseToLegacySubtitle(data, 0, data.size)
                    .takeIf { it.eventTimeCount > 0 }
            } catch (_: RuntimeException) {
                null
            }
            view.post {
                if (generation != ticket) return@post
                finishLoading()
                if (result == null) feedback(R.string.track_failed)
                else {
                    onLoaded()
                    selected = index
                    current = CaptionCursor(result)
                    committed?.invoke(identities[index - 1])
                }
            }
        }
    }

    /** Shift every line for this playback; the next frame redraws from the shifted clock. */
    // screen: docs/screens/tv-subtitle-controls.screen.md#behaviours
    var offsetMs = 0
        set(value) {
            if (field == value) return
            field = value
            current?.restart()
            update(lastPosition)
        }
    private var lastPosition = 0L

    fun update(positionMs: Long) {
        lastPosition = positionMs
        current?.frame(captionClock(positionMs, offsetMs))?.let(view::setCues)
    }
}

// A fresh cursor per file owns its word clock, including seeks within one event.
// spec: docs/specs/android-video.spec.md#styled-dialogue
@androidx.annotation.OptIn(androidx.media3.common.util.UnstableApi::class)
internal class CaptionCursor(private val track: Subtitle) {
    private val dialogue = DialogueClock()
    private var event = Int.MIN_VALUE

    // Media3 uses nonnegative indices or -1 for the end of the track.
    private companion object {
        const val BEFORE_START = -2
    }

    /** Forget the drawn event so a jump of the clock redraws even within one event. */
    fun restart() {
        event = Int.MIN_VALUE
        dialogue.clear()
    }

    // Null keeps the previous frame. An empty list explicitly clears the display.
    fun frame(positionMs: Long): List<Cue>? {
        if (positionMs < 0) {
            if (event == BEFORE_START) return null
            event = BEFORE_START
            dialogue.clear()
            return emptyList()
        }
        val position = positionMs.coerceAtMost(Long.MAX_VALUE / 1000)
        val time = position * 1000
        val next = track.getNextEventTimeIndex(time)
        if (event == next) return dialogue.frame(position)
        event = next
        val cues = track.getCues(time).filter { it.text != null && it.bitmap == null }
        dialogue.clear()
        if (cues.isEmpty()) return cues
        val index = (if (next < 0) track.eventTimeCount else next) - 1
        if (index < 0) return cues
        dialogue.receive(cues, track.getEventTime(index) / 1000)
        return dialogue.frame(position) ?: cues
    }
}

// spec: docs/specs/android-video.spec.md#transport
internal fun fileMime(format: String): String? = when (format) {
    "vtt" -> MimeTypes.TEXT_VTT
    "srt" -> MimeTypes.APPLICATION_SUBRIP
    "ass" -> MimeTypes.TEXT_SSA
    "ttml" -> MimeTypes.APPLICATION_TTML
    else -> null
}

private const val TEXT_LIMIT = 8 * 1024 * 1024
private const val VTT_HEADER = "WEBVTT"

/** Limit decompressed text even when the response has no declared size. */
// spec: docs/specs/android-video.spec.md#transport
internal fun readVtt(input: java.io.InputStream, limit: Int = TEXT_LIMIT): ByteArray {
    val data = readTextBytes(input, limit)
    val header = String(data, 0, minOf(10, data.size), Charsets.UTF_8).removePrefix("\uFEFF")
    if (!header.startsWith(VTT_HEADER) || header.getOrNull(VTT_HEADER.length) !in listOf(' ', '\t', '\r', '\n')) return byteArrayOf()
    return data
}

// spec: docs/specs/android-video.spec.md#transport
internal fun readTextBytes(input: java.io.InputStream, limit: Int = TEXT_LIMIT): ByteArray {
    val bytes = java.io.ByteArrayOutputStream()
    val block = ByteArray(DEFAULT_BUFFER_SIZE)
    while (true) {
        val count = input.read(block)
        if (count < 0) break
        if (count == 0 || count > limit - bytes.size()) return byteArrayOf()
        bytes.write(block, 0, count)
    }
    val data = bytes.toByteArray()
    return if (data.contains(0)) byteArrayOf() else data
}

// spec: docs/specs/android-video.spec.md#transport
internal class AssReader(private val stream: java.io.InputStream) {
    external fun dialogue(): ByteArray

    @Suppress("unused") // Called by the native streaming parser. Only -1 is a clean end.
    private fun read(block: ByteArray): Int = try {
        stream.read(block)
    } catch (_: java.io.IOException) {
        -2
    }
}
