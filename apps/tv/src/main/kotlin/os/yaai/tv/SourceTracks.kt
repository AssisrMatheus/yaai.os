package os.yaai.tv

import androidx.media3.common.C
import java.util.Locale
import java.util.MissingResourceException

// screen: docs/screens/tv-search.screen.md#behaviours
internal data class TrackIdentity(val language: String?, val role: Int, val label: String?, val forced: Boolean = false,
    val automatic: Boolean = false) {
    fun match(options: List<TrackIdentity>): Int? {
        if (language.isNullOrBlank() || language == "und") return null
        val matches = options.indices.filter { index ->
            val other = options[index]
            language.equals(other.language, ignoreCase = true) && role == other.role && forced == other.forced && automatic == other.automatic
        }
        return matches.singleOrNull() ?: matches.singleOrNull { !label.isNullOrBlank() && label == options[it].label }
    }
}

@androidx.annotation.OptIn(androidx.media3.common.util.UnstableApi::class)
internal fun VideoSurface.Choice.identity() = TrackIdentity(format.language, format.roleFlags, format.label,
    format.selectionFlags and C.SELECTION_FLAG_FORCED != 0)

/** A source switch never retains Media3 groups, streams or their credentials. */
@androidx.annotation.OptIn(androidx.media3.common.util.UnstableApi::class)
internal class SourceTracks(player: VideoSurface, val file: TrackIdentity? = null) {
    private val audio = player.choices(C.TRACK_TYPE_AUDIO).singleOrNull { it.selected }?.identity()
    private val text = player.choices(C.TRACK_TYPE_TEXT).singleOrNull { it.selected }?.identity()

    fun restore(player: VideoSurface, includeText: Boolean = true) {
        fun restore(type: Int, track: TrackIdentity?) {
            if (track == null) return
            val choices = player.choices(type)
            val index = track.match(choices.map { it.identity() }) ?: return
            if (!choices[index].selected) player.choose(type, choices[index])
        }
        restore(C.TRACK_TYPE_AUDIO, audio)
        if (includeText) restore(C.TRACK_TYPE_TEXT, text)
    }
}

// screen: docs/screens/tv-search.screen.md#behaviours
internal fun fileIdentity(tag: String, name: String, forced: Boolean = false, hearing: Boolean = false): TrackIdentity {
    val locale = Locale.forLanguageTag(tag.replace('_', '-'))
    val language = try {
        locale.isO3Language.takeIf { it.length == 3 && it != "und" }?.let {
            listOf(it, locale.script, locale.country).joinToString("-")
        }
    } catch (_: MissingResourceException) { null }
    val words = name.lowercase(Locale.ROOT).split(Regex("[^a-z]+"))
    var role = 0
    if ("commentary" in words) role = role or C.ROLE_FLAG_COMMENTARY
    if (hearing || "sdh" in words || "cc" in words || ("hearing" in words && "impaired" in words)) {
        role = role or C.ROLE_FLAG_CAPTION
    }
    return TrackIdentity(language, role, name, forced || "forced" in words)
}

// screen: docs/screens/youtube-playback-controls.screen.md#android-tv
internal fun trackDescription(language: String?, label: String?, codec: String?, channels: String?, gap: String): String {
    val source = label.orEmpty().trim()
    val repeatsLanguage = !language.isNullOrBlank() && source.startsWith(language, ignoreCase = true) &&
        source.getOrNull(language.length)?.isLetterOrDigit() != true
    val detail = if (repeatsLanguage) source.drop(language.orEmpty().length).trimStart(' ', '/', '-', ':') else source
    val facts = listOfNotNull(codec, channels).filterNot { detail.contains(it, ignoreCase = true) }
    val head = (listOfNotNull(language) + facts).filter(String::isNotBlank).distinct().joinToString(gap)
    return listOf(head, detail).filter(String::isNotBlank).joinToString("\n")
}
