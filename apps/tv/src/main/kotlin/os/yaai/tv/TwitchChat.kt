package os.yaai.tv

import java.util.concurrent.TimeUnit
import okhttp3.OkHttpClient
import okhttp3.Request
import okhttp3.Response
import okhttp3.WebSocket
import okhttp3.WebSocketListener
import org.json.JSONArray
import org.json.JSONObject

// spec: docs/specs/twitch-chat.spec.md#transport
private val loginPattern = Regex("[a-z0-9_]{1,25}")
private val messageId = Regex("[a-zA-Z0-9-]{1,64}")
private val emoteId = Regex("[a-zA-Z0-9_-]{1,80}")

internal data class TwitchRun(val text: String, val image: String? = null)
internal data class TwitchMessage(val id: String, val author: String, val runs: List<TwitchRun>, val badges: List<String>)

// spec: docs/specs/twitch-chat.spec.md#badges
internal val twitchBadgeKey = Regex("[a-zA-Z0-9_-]{1,80}/[a-zA-Z0-9_-]{1,80}")

/** Keep the provider's order. A badge set has only one active version per author. */
private fun twitchBadges(tag: String): List<String> =
    if (tag.isEmpty()) emptyList() else tag.splitToSequence(',')
        .filter(twitchBadgeKey::matches).distinctBy { it.substringBefore('/') }.take(6).toList()

// spec: docs/specs/twitch-chat.spec.md#emotes
/** IRC counts code points, while Android spans use UTF-16 indices. */
private fun twitchRuns(body: String, emotes: String): List<TwitchRun> {
    if (emotes.isEmpty() || '.' in emotes) return listOf(TwitchRun(body))
    val length = body.codePointCount(0, body.length)
    val ranges = sortedMapOf<Int, Pair<Int, String>>()
    for (group in emotes.split('/')) {
        val id = group.substringBefore(':')
        if (!emoteId.matches(id)) continue
        for (span in group.substringAfter(':', "").split(',')) {
            val start = span.substringBefore('-').toIntOrNull() ?: continue
            val end = span.substringAfter('-', "").toIntOrNull() ?: continue
            if (start !in 0 until length || end !in start until length) continue
            ranges[start] = end to id
            if (ranges.size >= 64) break
        }
        if (ranges.size >= 64) break
    }
    return buildList {
        var offset = 0
        for ((start, range) in ranges) {
            val from = body.offsetByCodePoints(0, start)
            if (from < offset) continue
            if (from > offset) add(TwitchRun(body.substring(offset, from)))
            offset = body.offsetByCodePoints(0, range.first + 1)
            add(TwitchRun(body.substring(from, offset),
                "https://static-cdn.jtvnw.net/emoticons/v2/${range.second}/static/dark/2.0"))
        }
        if (offset < body.length) add(TwitchRun(body.substring(offset)))
    }
}

// spec: docs/specs/twitch-chat.spec.md#transport
internal fun twitchMessage(line: String, login: String): TwitchMessage? {
    if (!loginPattern.matches(login) || line.length > 8192 || !line.startsWith('@')) return null
    val fields = line.split(' ', limit = 5)
    if (fields.size != 5 || !fields[1].startsWith(':') || fields[2] != "PRIVMSG" ||
        fields[3] != "#$login" || !fields[4].startsWith(':')) return null
    val body = fields[4].drop(1)
    if (body.length !in 1..1024 || body.isBlank()) return null
    val tags = fields[0].drop(1).split(';')
    fun tag(key: String) = tags.firstOrNull { it.startsWith("$key=") }?.substringAfter('=').orEmpty()
    val id = tag("id")
    val author = tag("display-name").ifBlank { fields[1].drop(1).substringBefore('!') }
    if (!messageId.matches(id) || author.length !in 1..64) return null
    return TwitchMessage(id, author, twitchRuns(body, tag("emotes")), twitchBadges(tag("badges")))
}

// spec: docs/specs/twitch-chat.spec.md#transport
/** Socket callbacks publish only complete rows. A slow reader drops the oldest pending rows. */
internal class TwitchInbox<T> {
    private var pending = ArrayDeque<T>()

    @Synchronized fun add(value: T) {
        if (pending.size == 100) pending.removeFirst()
        pending.addLast(value)
    }

    @Synchronized fun drain(): List<T> = pending.also { pending = ArrayDeque() }
}

// spec: docs/specs/twitch-chat.spec.md#transport
/** One subscription per open panel. Never pass account credentials to the chat adapter. */
internal class TwitchChat(private val login: String, val broadcasterId: String) : WebSocketListener() {
    private val incoming = TwitchInbox<JSONObject>()
    private val client = OkHttpClient.Builder().followRedirects(false)
        .pingInterval(30, TimeUnit.SECONDS).build()
    private val started = System.nanoTime()
    @Volatile private var joined = false
    @Volatile private var failed = false
    private val socket = if (loginPattern.matches(login)) client.newWebSocket(
        Request.Builder().url("wss://irc-ws.chat.twitch.tv/").header("Sec-WebSocket-Protocol", "irc").build(),
        this
    ) else null

    override fun onOpen(webSocket: WebSocket, response: Response) {
        webSocket.send("PASS anonymous")
        webSocket.send("NICK justinfan${kotlin.random.Random.nextInt(10000, 1000000)}")
        webSocket.send("CAP REQ :twitch.tv/commands twitch.tv/tags")
        webSocket.send("JOIN #$login")
    }

    override fun onMessage(webSocket: WebSocket, text: String) {
        if (text.length > 256 * 1024) return
        for (line in text.lineSequence()) {
            when {
                line.startsWith("PING ") -> webSocket.send("PONG " + line.drop(5).take(256))
                line.endsWith(" :tmi.twitch.tv ROOMSTATE #$login") -> joined = true
                line.startsWith(":tmi.twitch.tv RECONNECT") ||
                    line.startsWith(":tmi.twitch.tv NOTICE *") -> {
                    failed = true
                    webSocket.cancel()
                    return
                }
                else -> {
                    val message = twitchMessage(line, login) ?: continue
                    joined = true
                    val runs = JSONArray()
                    for (run in message.runs) runs.put(JSONObject().put("text", run.text).put("image", run.image))
                    val row = JSONObject().put("id", message.id).put("author", message.author).put("runs", runs)
                    if (message.badges.isNotEmpty()) row.put("twitchBadges", JSONArray(message.badges))
                    incoming.add(row)
                }
            }
        }
    }

    override fun onClosing(webSocket: WebSocket, code: Int, reason: String) {
        failed = true
        webSocket.close(1000, null)
    }

    override fun onFailure(webSocket: WebSocket, t: Throwable, response: Response?) {
        failed = true
    }

    fun page(): JSONObject {
        if (failed || socket == null || (!joined && System.nanoTime() - started >= TimeUnit.SECONDS.toNanos(15))) {
            return JSONObject().put("error", true)
        }
        return JSONObject().put("rows", JSONArray(incoming.drain())).put("more", true).put("delay", 1000)
    }

    fun close() {
        client.dispatcher.executorService.execute {
            socket?.cancel()
            client.closePlayback()
        }
    }
}
