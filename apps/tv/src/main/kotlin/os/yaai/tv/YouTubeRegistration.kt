package os.yaai.tv

import android.content.Context
import android.content.RestrictionsManager
import org.json.JSONObject
import java.io.FileNotFoundException

// spec: docs/specs/youtube-source.spec.md#device-authorization
// One snapshot for the account worker and Settings. Never render or log the registration.
internal class YouTubeRegistration private constructor(val clientId: String, private val secret: String) {
    fun workerBytes(): ByteArray = JSONObject().put("clientId", clientId)
        .put("clientSecret", secret).toString().toByteArray()

    internal sealed interface State {
        data class Configured(val registration: YouTubeRegistration) : State
        data object Rejected : State
        data object Absent : State

        fun workerBytes(): ByteArray = when (this) {
            is Configured -> registration.workerBytes()
            Rejected -> REJECTED_BYTES.copyOf()
            Absent -> byteArrayOf()
        }

        fun settingsClientId(): String = when (this) {
            is Configured -> registration.clientId
            Rejected, Absent -> ""
        }

        fun allowsDiscovery(): Boolean = this is Absent
    }

    companion object {
        private const val ID = "youtubeClientId"
        private const val SECRET = "youtubeClientSecret"
        private const val MAX_BYTES = 4096
        private val REJECTED_BYTES = "{}".toByteArray()

        fun loadState(context: Context): State {
            val policy = try {
                requireNotNull(context.getSystemService(RestrictionsManager::class.java))
                    .applicationRestrictions
            } catch (_: Throwable) {
                return State.Rejected
            }
            if (policy.containsKey(ID) || policy.containsKey(SECRET)) {
                return resolve(
                    policyPresent = true,
                    policyId = policy.getString(ID),
                    policySecret = policy.getString(SECRET),
                    assetPresent = false,
                    assetId = null,
                    assetSecret = null
                )
            }
            val assetBytes = try {
                context.assets.open("tv-client.json").use { it.readBytes() }
            } catch (_: FileNotFoundException) {
                return State.Absent
            } catch (_: Throwable) {
                return State.Rejected
            }
            return try {
                val parsed = runCatching {
                    val config = JSONObject(assetBytes.toString(Charsets.UTF_8))
                    if (config.length() == 2) Pair(config.opt("clientId"), config.opt("clientSecret")) else null
                }.getOrNull()
                resolve(
                    policyPresent = false,
                    policyId = null,
                    policySecret = null,
                    assetPresent = true,
                    assetId = parsed?.first,
                    assetSecret = parsed?.second
                )
            } finally {
                assetBytes.fill(0)
            }
        }

        internal fun resolve(
            policyPresent: Boolean,
            policyId: Any?,
            policySecret: Any?,
            assetPresent: Boolean,
            assetId: Any?,
            assetSecret: Any?
        ): State {
            if (policyPresent) {
                return from(policyId, policySecret)?.let(State::Configured) ?: State.Rejected
            }
            if (!assetPresent) return State.Absent
            return from(assetId, assetSecret)?.let(State::Configured) ?: State.Rejected
        }

        internal fun from(id: Any?, secret: Any?): YouTubeRegistration? {
            if (id !is String || secret !is String || !valid(id) || !valid(secret)) return null
            return YouTubeRegistration(id, secret)
        }

        private fun valid(value: String) = value.length in 1..MAX_BYTES &&
            value.all { it in '!'..'~' && it != '"' && it != '\\' }
    }
}
