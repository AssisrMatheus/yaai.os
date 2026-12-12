package os.yaai.tv

import androidx.media3.extractor.text.Subtitle
import androidx.media3.extractor.text.webvtt.WebvttParser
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
    private val feedback: (Int) -> Unit
) {
    private var current: Subtitle? = null
    private var event = Int.MIN_VALUE
    @Volatile private var generation = 0L
    var selected = 0
        private set
    val labels = listOf(view.context.getString(R.string.track_off)) + List(tracks.length()) { i ->
        val row = tracks.getJSONObject(i)
        val name = row.getString("name")
        val auto = view.context.getString(R.string.track_auto)
        if (row.getBoolean("automatic") && !name.contains(auto, ignoreCase = true) && !name.contains("auto-", ignoreCase = true)) "$name · $auto" else name
    }
    private val languages = List(tracks.length()) { i ->
        val row = tracks.getJSONObject(i)
        SubtitleLanguage(row.getString("language"), row.getBoolean("automatic"))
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

    fun choose(index: Int) {
        finishLoading()
        val ticket = ++generation
        if (index == 0) {
            current = null
            selected = 0
            view.setCues(emptyList())
            return
        }
        view.postDelayed(loading, 450L)
        resolver.execute {
            if (ticket != generation) return@execute
            val data = fetch(index - 1)
            if (ticket != generation) return@execute
            val result = try {
                if (data.isEmpty()) null else WebvttParser().parseToLegacySubtitle(data, 0, data.size)
                    .takeIf { it.eventTimeCount > 0 }
            } catch (_: RuntimeException) {
                null
            }
            view.post {
                if (generation != ticket) return@post
                finishLoading()
                if (result == null) feedback(R.string.track_failed)
                else {
                    selected = index
                    current = result
                    event = Int.MIN_VALUE
                }
            }
        }
    }

    fun update(positionMs: Long) {
        val text = current ?: return
        val time = positionMs.coerceIn(0, Long.MAX_VALUE / 1000) * 1000
        val next = text.getNextEventTimeIndex(time)
        if (event == next) return
        event = next
        view.setCues(text.getCues(time).filter { it.text != null && it.bitmap == null })
    }
}
