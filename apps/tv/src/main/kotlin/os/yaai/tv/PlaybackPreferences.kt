package os.yaai.tv

import android.content.SharedPreferences
import java.security.MessageDigest

// spec: docs/specs/android-video.spec.md#remembered-playback-choices
internal data class FileQuality(val detail: String, val height: Int? = null)

// spec: docs/specs/android-video.spec.md#remembered-playback-choices
/** Bind once per open so late completions can never write the next viewer's choices. */
internal class PlaybackPreferences(
    private val scope: String,
    private val read: (String) -> String?,
    private val write: (String, String?) -> Unit
) {
    constructor(scope: String, store: SharedPreferences) : this(scope,
        { key -> store.getString(key, null) },
        { key, value -> store.edit().putString(key, value).apply() })

    private fun get(name: String) = read("$scope/$name")
    private fun put(name: String, value: String?) = write("$scope/$name", value)

    // The resolver performs the first read, which can wait on Android's preferences loader.
    var speed: Int? = get("speed")?.toIntOrNull()
        set(value) {
            field = value
            put("speed", value?.toString())
        }
    var height: Int?
        get() = get("height")?.toIntOrNull()
        set(value) = put("height", value?.takeIf { it > 0 }?.toString())

    fun saveRecordingAudio(name: String) = put("recordingAudio", digest(name))
    fun recordingAudio(names: List<String>): Int? {
        val saved = get("recordingAudio") ?: return null
        return names.indices.singleOrNull { digest(names[it]) == saved }
    }

    fun saveMode(mode: VideoDelivery) = put("quality", mode.wire)
    fun mode() = get("quality")?.let { saved -> VideoDelivery.entries.find { it.wire == saved } }

    fun saveFile(file: FileQuality) {
        put("quality", file.detail.takeIf { it.isNotBlank() }?.let { "file/${file.height ?: 0}/" + digest(it) })
    }

    fun file(files: List<FileQuality>): Int? {
        val saved = get("quality")?.takeIf { it.startsWith("file/") }?.removePrefix("file/") ?: return null
        val exact = files.indices.filter { digest(files[it].detail) == saved.substringAfter('/') }
        if (exact.isNotEmpty()) return exact.singleOrNull()
        val height = saved.substringBefore('/').toIntOrNull()?.takeIf { it > 0 } ?: return null
        return files.indices.singleOrNull { files[it].height == height }
    }

    fun saveAudio(track: TrackIdentity) = put("audio", track.token())
    fun audio(tracks: List<TrackIdentity>) = match(get("audio"), tracks)

    val captionsOff get() = get("text") == "off"
    fun saveText(track: TrackIdentity?) = put("text", if (track == null) "off" else track.token())
    fun text(tracks: List<TrackIdentity>) = match(get("text"), tracks)

    /** Prefer the same label among same-language variants. Never guess among remaining ties. */
    private fun match(saved: String?, tracks: List<TrackIdentity>): Int? {
        if (saved == null || saved == "off") return null
        val tokens = tracks.map { it.token() }
        val exact = tokens.indices.filter { tokens[it] == saved }
        if (exact.isNotEmpty()) return exact.singleOrNull()
        val languageRole = saved.substringBefore('/')
        if (languageRole == "unknown") return null
        return tokens.indices.singleOrNull { tokens[it]?.substringBefore('/') == languageRole }
    }

    private fun TrackIdentity.token(): String? {
        val tag = language?.takeIf { it.isNotBlank() && it != "und" }
        val name = label?.takeIf { it.isNotBlank() }
        if (tag == null && name == null) return null
        val group = tag?.let { digest("${it.lowercase()}:$role:$forced:$automatic") } ?: "unknown"
        return group + "/" + digest("$role:$forced:$automatic:" + name.orEmpty())
    }

    private fun digest(value: String) = java.util.Base64.getUrlEncoder().withoutPadding()
        .encodeToString(MessageDigest.getInstance("SHA-256").digest(value.toByteArray()))
}

// spec: docs/specs/android-video.spec.md#remembered-playback-choices
internal fun playbackScope(viewer: Long, youtube: Boolean, group: String?): String? {
    if (viewer <= 0) return null
    if (youtube) return "$viewer/youtube"
    return group?.takeIf { it.length == 64 && it.all { c -> c in '0'..'9' || c in 'a'..'f' } }
        ?.let { "$viewer/library/$it" }
}
