package os.yaai.tv

import android.os.Handler
import android.os.Looper
import android.os.SystemClock
import java.util.concurrent.Executors
import java.util.concurrent.TimeUnit
import org.json.JSONObject

// spec: docs/specs/twitch.spec.md#device-authorization
internal fun nextPollSeconds(error: String, interval: Long): Long? = when (error) {
    "authorization_pending" -> interval
    "slow_down" -> interval + 5
    else -> null
}

// spec: docs/specs/twitch.spec.md#device-authorization
internal enum class TwitchStatus { CONNECTED, DISCONNECTED, UNAVAILABLE, PUBLIC_CLIENT_REQUIRED }

/** The serial worker owns grants. Directory workers only borrow a short-lived access token. */
internal class TwitchAccount(private val directory: () -> String, private val client: String) {
    private external fun fetch(operation: String, argument: String, client: String, token: String): String
    private external fun credential(directory: String, viewer: Long, client: String, operation: String, token: String): String?

    val configured get() = client.isNotEmpty()
    private val main = Handler(Looper.getMainLooper())
    private val worker = Executors.newSingleThreadScheduledExecutor()
    private val reads = Executors.newFixedThreadPool(4)
    @Volatile private var generation = 0L
    @Volatile private var profile = 0L
    private var access = ""
    private var renewAt = 0L
    private val pending = mutableMapOf<Long, JSONObject>()
    private var validateAt = 0L
    // spec: docs/specs/tv-prefetch.spec.md#handover
    // Single-use directory sections and one playback plan, owned by the selected viewer.
    private val ahead = TakeOnce<String, JSONObject>(60_000) { SystemClock.elapsedRealtime() }
    private val plans = TakeOnce<String, JSONObject>(TWITCH_PLAN_MS, 1) { SystemClock.elapsedRealtime() }

    private fun command(name: String, argument: String = "", token: String = "") =
        JSONObject(fetch(name, argument, client, token))

    private fun store(operation: String, value: String = "") =
        credential(directory(), profile, client, operation, value)

    private fun install(grant: JSONObject): Boolean {
        pending[profile] = grant
        if (store("save", grant.getString("refresh_token")) == null) return false
        pending.remove(profile)
        access = grant.getString("access_token")
        validateAt = 0L
        renewAt = SystemClock.elapsedRealtime() + (grant.getLong("expires_in") - 60).coerceAtLeast(0) * 1000
        return true
    }

    private fun select(viewer: Long) {
        if (viewer != profile) {
            profile = viewer
            access = ""
            ahead.clear()
            plans.clear()
        }
    }

    // spec: docs/specs/twitch.spec.md#device-authorization
    private fun authorize(): TwitchStatus {
        if (!configured) return TwitchStatus.DISCONNECTED
        pending[profile]?.let { if (!install(it)) return TwitchStatus.UNAVAILABLE }
        if (access.isNotEmpty() && SystemClock.elapsedRealtime() < renewAt) return validate()
        val refresh = store("load") ?: return TwitchStatus.UNAVAILABLE
        if (refresh.isEmpty()) return TwitchStatus.DISCONNECTED
        val result = command("refresh", token = refresh)
        when (result.optString("error")) {
            "client_secret_required" -> return TwitchStatus.PUBLIC_CLIENT_REQUIRED
            "unauthorized" -> {
                access = ""
                return if (store("forget") != null) TwitchStatus.DISCONNECTED else TwitchStatus.UNAVAILABLE
            }
        }
        if (!result.has("access_token") || !install(result)) return TwitchStatus.UNAVAILABLE
        return validate()
    }

    private fun validate(): TwitchStatus {
        val now = SystemClock.elapsedRealtime()
        if (now < validateAt) return TwitchStatus.CONNECTED
        val reply = command("validate", token = access)
        if (!reply.has("user_id")) {
            if (reply.optString("error") == "unauthorized") renewAt = 0
            return TwitchStatus.UNAVAILABLE
        }
        validateAt = now + TimeUnit.HOURS.toMillis(1)
        return TwitchStatus.CONNECTED
    }

    fun restore(viewer: Long, done: (TwitchStatus) -> Unit) {
        val ticket = ++generation
        worker.execute {
            if (ticket != generation) return@execute
            select(viewer)
            val result = authorize()
            main.post { if (ticket == generation) done(result) }
        }
    }

    fun disconnect(viewer: Long, done: (Boolean) -> Unit) {
        val ticket = ++generation
        worker.execute {
            select(viewer)
            val success = store("forget") != null
            if (success) {
                access = ""
                pending.remove(profile)
                ahead.clear()
            }
            main.post { if (ticket == generation) done(success) }
        }
    }

    fun connect(viewer: Long, showCode: (String, String) -> Unit, done: (Boolean) -> Unit) {
        val ticket = ++generation
        fun finish(success: Boolean) = main.post { if (ticket == generation) done(success) }
        worker.execute {
            select(viewer)
            val grant = command("device")
            if (ticket != generation) return@execute
            if (!grant.has("device_code")) {
                finish(false)
                return@execute
            }
            val code = grant.getString("user_code")
            val expiry = SystemClock.elapsedRealtime() + grant.getLong("expires_in") * 1000
            main.post { if (ticket == generation) showCode(code, grant.getString("verification_uri")) }
            fun poll(interval: Long) {
                worker.schedule({
                    if (ticket != generation) return@schedule
                    if (SystemClock.elapsedRealtime() >= expiry) {
                        finish(false)
                        return@schedule
                    }
                    val reply = command("poll", grant.getString("device_code"))
                    if (ticket != generation) return@schedule
                    val delay = nextPollSeconds(reply.optString("error"), interval)
                    if (delay != null) poll(delay)
                    else finish(reply.has("refresh_token") && install(reply))
                }, interval, TimeUnit.SECONDS)
            }
            poll(grant.getLong("interval"))
        }
    }

    // spec: docs/specs/twitch.spec.md#directory
    fun read(name: String, argument: String = "", done: (JSONObject) -> Unit) {
        val ticket = generation
        fun publish(result: JSONObject) = main.post { if (ticket == generation) done(result) }
        fun request(retry: Boolean) {
            worker.execute {
                if (ticket != generation) return@execute
                if (authorize() != TwitchStatus.CONNECTED) {
                    publish(JSONObject().put("error", "unavailable"))
                    return@execute
                }
                ahead.take("$name|$argument")?.let {
                    publish(it)
                    return@execute
                }
                val token = access
                reads.execute read@{
                    if (ticket != generation) return@read
                    val result = command(name, argument, token)
                    if (ticket != generation) return@read
                    if (retry && result.optString("error") == "unauthorized") {
                        worker.execute {
                            if (ticket == generation) {
                                if (token == access) renewAt = 0
                                request(false)
                            }
                        }
                    } else publish(result)
                }
            }
        }
        request(true)
    }

    // spec: docs/specs/tv-prefetch.spec.md#intents
    // Read the Live sections for the viewer who is about to open them. Nothing is published.
    fun prefetch(viewer: Long, sections: List<String>) {
        worker.execute {
            select(viewer)
            if (authorize() != TwitchStatus.CONNECTED) return@execute
            val token = access
            for (name in sections) if (!ahead.holds("$name|")) reads.execute {
                val result = command(name, "", token)
                if (result.has("rows") && viewer == profile) ahead.put("$name|", result)
            }
        }
    }

    // spec: docs/specs/twitch.spec.md#playback
    fun alternative(channel: String, ios: Boolean): String? =
        JSONObject(fetch(if (ios) "iossite" else "popout", channel, "", ""))
            .optString("video").takeIf { it.isNotEmpty() }

    // spec: docs/specs/tv-prefetch.spec.md#intents
    fun prepare(channel: String) {
        reads.execute {
            val plan = JSONObject(fetch("playback", channel, "", ""))
            if (plan.has("video")) plans.put(channel, plan)
        }
    }

    // spec: docs/specs/twitch.spec.md#playback
    fun playback(channel: String, done: (JSONObject) -> Unit) {
        val ticket = generation
        reads.execute {
            if (ticket != generation) return@execute
            val plan = plans.take(channel) ?: JSONObject(fetch("playback", channel, "", ""))
            main.post { if (ticket == generation) done(plan) }
        }
    }

    fun cancel() { generation++ }
    fun destroy() {
        cancel()
        reads.shutdownNow()
        worker.shutdownNow()
    }
}
