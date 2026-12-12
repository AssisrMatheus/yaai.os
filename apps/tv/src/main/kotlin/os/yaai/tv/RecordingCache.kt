package os.yaai.tv

import okhttp3.HttpUrl.Companion.toHttpUrlOrNull
import java.security.MessageDigest
import java.util.Base64

// spec: docs/specs/android-video.spec.md#disk-read-ahead
internal fun opaque(vararg fields: String): String {
    val digest = MessageDigest.getInstance("SHA-256")
    fields.forEach {
        val bytes = it.toByteArray()
        digest.update("${bytes.size}:".toByteArray())
        digest.update(bytes)
    }
    return Base64.getUrlEncoder().withoutPadding().encodeToString(digest.digest())
}

/** The enclosing directory already binds the viewer and recording. Never store the URL. */
internal class RecordingCache(viewer: Long, private val provider: String, item: String, headers: Map<String, String>) {
    val folder = "vod-" + opaque(viewer.toString(), provider, item,
        *headers.toSortedMap().flatMap { listOf(it.key, it.value) }.toTypedArray())

    fun resource(address: String): String {
        val url = address.toHttpUrlOrNull() ?: return opaque(address)
        if (provider == "jellyfin") {
            val builder = url.newBuilder()
            url.queryParameterNames.filter { it.equals("PlaySessionId", true) }.forEach(builder::removeAllQueryParameters)
            return opaque(builder.build().toString())
        }
        if (provider == "youtube" && url.isHttps && url.host.endsWith(".googlevideo.com") &&
            url.encodedPath == "/videoplayback") {
            val version = listOf("itag", "clen", "lmt").map { field ->
                url.queryParameterValues(field).singleOrNull()?.toLongOrNull()?.takeIf { it > 0 }
                    ?: return opaque(address)
            }
            return opaque("youtube", version.joinToString("/"), url.queryParameter("xtags").orEmpty(),
                url.queryParameter("audio_track_id").orEmpty())
        }
        return opaque(address)
    }
}
