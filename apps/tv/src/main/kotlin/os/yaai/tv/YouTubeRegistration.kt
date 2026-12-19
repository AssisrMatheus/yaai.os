package os.yaai.tv

import android.content.Context
import android.content.RestrictionsManager
import org.json.JSONObject

// spec: docs/specs/youtube-source.spec.md#device-authorization
// One snapshot for the account worker and Settings. Never render or log the registration.
internal class YouTubeRegistration private constructor(val clientId: String, private val secret: String) {
    fun workerBytes(): ByteArray = JSONObject().put("clientId", clientId)
        .put("clientSecret", secret).toString().toByteArray()

    companion object {
        private const val ID = "youtubeClientId"
        private const val SECRET = "youtubeClientSecret"
        private const val MAX_BYTES = 4096

        fun load(context: Context): YouTubeRegistration? = runCatching {
            val policy = requireNotNull(context.getSystemService(RestrictionsManager::class.java))
                .applicationRestrictions
            if (policy.containsKey(ID) || policy.containsKey(SECRET)) {
                from(policy.getString(ID), policy.getString(SECRET))
            } else {
                val bytes = context.assets.open("tv-client.json").use { it.readBytes() }
                try {
                    val config = JSONObject(bytes.toString(Charsets.UTF_8))
                    if (config.length() == 2) from(config.opt("clientId"), config.opt("clientSecret")) else null
                } finally {
                    bytes.fill(0)
                }
            }
        }.getOrNull()

        internal fun from(id: Any?, secret: Any?): YouTubeRegistration? {
            if (id !is String || secret !is String || !valid(id) || !valid(secret)) return null
            return YouTubeRegistration(id, secret)
        }

        private fun valid(value: String) = value.length in 1..MAX_BYTES &&
            value.all { it in '!'..'~' && it != '"' && it != '\\' }
    }
}
