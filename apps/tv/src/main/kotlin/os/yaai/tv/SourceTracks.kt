package os.yaai.tv

import androidx.media3.common.C

// screen: docs/screens/tv-search.screen.md#behaviours
internal data class TrackIdentity(val language: String?, val role: Int, val label: String?) {
    fun match(options: List<TrackIdentity>): Int? {
        if (language.isNullOrBlank() || language == "und") return null
        val matches = options.indices.filter { index ->
            val other = options[index]
            language.equals(other.language, ignoreCase = true) && role == other.role
        }
        return matches.singleOrNull() ?: matches.singleOrNull { !label.isNullOrBlank() && label == options[it].label }
    }
}

@androidx.annotation.OptIn(androidx.media3.common.util.UnstableApi::class)
private fun VideoSurface.Choice.identity() = TrackIdentity(format.language, format.roleFlags, format.label)

/** A source switch never retains Media3 groups, streams or their credentials. */
@androidx.annotation.OptIn(androidx.media3.common.util.UnstableApi::class)
internal class SourceTracks(player: VideoSurface) {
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
