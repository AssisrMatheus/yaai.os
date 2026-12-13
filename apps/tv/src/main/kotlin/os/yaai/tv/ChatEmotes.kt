package os.yaai.tv

import android.content.res.Resources
import android.graphics.BitmapFactory
import android.graphics.drawable.BitmapDrawable
import android.graphics.drawable.ColorDrawable
import android.os.Handler
import android.os.Looper
import android.os.SystemClock
import android.text.SpannableStringBuilder
import android.text.Spanned
import android.text.style.DynamicDrawableSpan
import android.text.style.ImageSpan
import android.util.LruCache
import java.io.IOException
import java.net.URI
import java.net.URISyntaxException
import kotlin.math.roundToInt
import java.util.concurrent.Executors
import java.util.concurrent.TimeUnit
import okhttp3.OkHttpClient
import okhttp3.Request
import org.json.JSONArray
import org.json.JSONException
import org.json.JSONObject

// spec: docs/specs/twitch-chat.spec.md#emotes
private val twitchImage = Regex("https://static-cdn[.]jtvnw[.]net/emoticons/v2/[a-zA-Z0-9_-]{1,80}/static/dark/2[.]0")
private val bttvId = Regex("[a-f0-9]{24}")

// spec: docs/specs/twitch-chat.spec.md#badges
private val twitchBadgeImage = Regex(
    "https://static-cdn[.]jtvnw[.]net/badges/v1/[0-9a-fA-F]{8}(?:-[0-9a-fA-F]{4}){3}-[0-9a-fA-F]{12}/[123]"
)

internal data class TwitchBadge(val title: String, val image: String)

internal fun twitchBadge(key: String, title: String, image: String): TwitchBadge? =
    if (twitchBadgeKey.matches(key) && title.length in 1..128 && title.isNotBlank() &&
        twitchBadgeImage.matches(image)) TwitchBadge(title, image) else null

internal fun channelCatalogue(id: String?): String? =
    if (id != null && Regex("[1-9][0-9]{0,19}").matches(id)) "https://api.betterttv.net/3/cached/users/twitch/$id"
    else null

// screen: docs/screens/youtube-playback-controls.screen.md#android-tv
internal fun youtubeCatalogue(id: String?): String? =
    if (id != null && Regex("UC[A-Za-z0-9_-]{22}").matches(id)) "https://api.betterttv.net/3/cached/users/youtube/$id"
    else null

internal fun betterTtvCode(code: String, id: String) =
    code.length in 1..64 && code.none { it.isWhitespace() } && bttvId.matches(id)

// spec: docs/specs/twitch-chat.spec.md#emotes
/** Match only the message body. Keep offsets in UTF-16 for Android spans. */
internal inline fun <T : Any> betterTtvMatches(
    label: CharSequence, start: Int, channel: Map<String, T>, global: Map<String, T>, seven: Map<String, T> = emptyMap(),
    match: (Int, Int, T) -> Unit
) {
    if (channel.isEmpty() && global.isEmpty() && seven.isEmpty()) return
    // Copy the characters once. Slicing a SpannableStringBuilder also copies span metadata.
    val text = label.toString()
    var offset = start
    while (offset < text.length) {
        if (text[offset].isWhitespace()) {
            offset++
            continue
        }
        val from = offset
        while (offset < text.length && !text[offset].isWhitespace()) offset++
        if (offset - from > 64) continue
        val word = text.substring(from, offset)
        val id = channel[word] ?: seven[word] ?: global[word] ?: continue
        match(from, offset, id)
    }
}

// spec: docs/specs/twitch-chat.spec.md#emotes
/** The extensionless URL can return a whole animation larger than our bounded image read. */
internal fun betterTtvImage(id: String, height: Int): String {
    val tier = when {
        height <= 28 -> 1
        height <= 56 -> 2
        else -> 3
    }
    return "https://cdn.betterttv.net/emote/$id/${tier}x.png"
}

internal data class ChatEmote(val id: String, val animated: Boolean, val seven: Boolean = false) {
    fun still(height: Int): String = when {
        !seven -> betterTtvImage(id, height)
        animated -> "https://cdn.7tv.app/emote/$id/2x_static.webp"
        else -> "https://cdn.7tv.app/emote/$id/2x.webp"
    }

    fun motion(tier: Int): String? = when {
        !animated -> null
        seven -> "https://cdn.7tv.app/emote/$id/${tier}x.webp"
        else -> "https://cdn.betterttv.net/emote/$id/${tier}x.gif"
    }
}

private fun catalogue(rows: JSONArray?): Map<String, ChatEmote> = buildMap {
    if (rows == null) return@buildMap
    for (index in 0 until rows.length().coerceAtMost(512)) {
        val item = rows.optJSONObject(index) ?: continue
        val id = item.opt("id") as? String ?: continue
        val code = item.opt("code") as? String ?: continue
        if (betterTtvCode(code, id)) put(code, ChatEmote(id, item.optBoolean("animated") || item.optString("imageType") == "gif"))
    }
}

// screen: docs/screens/youtube-playback-controls.screen.md#android-tv
private val standardEmoji = Regex("https://www[.]youtube[.]com/s/gaming/emoji/[A-Fa-f0-9]+/emoji_u[A-Fa-f0-9]+(?:_[A-Fa-f0-9]+)*[.]png")

internal fun allowedChatImage(url: String, liveEmoji: Boolean = false, twitch: Boolean = false): Boolean {
    if (url.length !in 1..2048) return false
    if (twitch) return liveEmoji && twitchImage.matches(url)
    if (liveEmoji && standardEmoji.matches(url)) return true
    val address = try { URI(url) } catch (_: URISyntaxException) { return false }
    return address.scheme == "https" && address.rawAuthority in setOf("yt3.ggpht.com", "yt3.googleusercontent.com") &&
        !address.rawPath.isNullOrBlank() && address.rawFragment == null
}

// screen: docs/screens/youtube-playback-controls.screen.md#android-tv
internal fun emoteBounds(width: Int, height: Int, target: Int): Pair<Int, Int> {
    val scale = minOf(target.toFloat() / height, target * 3f / width)
    return (width * scale).roundToInt().coerceAtLeast(1) to (height * scale).roundToInt().coerceAtLeast(1)
}

// screen: docs/screens/youtube-playback-controls.screen.md#android-tv
/** Only visible rows request images. No chat, account headers or cookies go to either CDN. */
internal class ChatEmotes(betterTtv: Boolean, broadcasterId: String? = null, motion: Boolean = false,
                          youtubeChannel: String? = null,
                          private val client: OkHttpClient = OkHttpClient.Builder().followRedirects(false)
                              .callTimeout(5, TimeUnit.SECONDS).build(),
                          private val changed: () -> Unit) {
    private class NativeRange
    private val worker = Executors.newFixedThreadPool(if (broadcasterId == null) 2 else 3)
    private val main = Handler(Looper.getMainLooper())
    private var closed = false
    private var codes = emptyMap<String, ChatEmote>()
    private val twitch = broadcasterId != null
    private var badges: Map<String, TwitchBadge>? = null
    private var channelCodes = emptyMap<String, ChatEmote>()
    private var sevenCodes = emptyMap<String, ChatEmote>()
    private val animations = if (motion) ChatMotion() else null
    private val pending = mutableSetOf<String>()
    private val retryAfter = LruCache<String, Long>(256)
    // One panel owns up to 8 MiB of successful frames, keyed by public asset URL and playback mode.
    private val images = object : LruCache<String, ChatImage>(8 * 1024 * 1024) {
        override fun sizeOf(key: String, value: ChatImage) = value.bytes
        // A crowded viewport may itself exceed the budget. Avoid a fetch on every rebind.
        override fun entryRemoved(evicted: Boolean, key: String, oldValue: ChatImage, newValue: ChatImage?) {
            if (evicted && !closed) retryAfter.put(key, SystemClock.elapsedRealtime() + 30_000L)
        }
    }
    private val refresh = Runnable { if (!closed) changed() }

    init {
        if (betterTtv) {
            loadCatalogue("https://api.betterttv.net/3/cached/emotes/global", false)
            if (!twitch) youtubeCatalogue(youtubeChannel)?.let { loadCatalogue(it, true) }
            channelCatalogue(broadcasterId)?.let {
                loadCatalogue(it, true)
                worker.execute {
                    val data = read("https://7tv.io/v3/users/twitch/$broadcasterId", 4 * 1024 * 1024) ?: return@execute
                    val entries = sevenCatalogue(data)
                    main.post {
                        if (!closed && entries.isNotEmpty()) {
                            sevenCodes = entries
                            changed()
                        }
                    }
                }
            }
        }
    }

    // spec: docs/specs/twitch-chat.spec.md#emotes
    private fun loadCatalogue(url: String, channel: Boolean) {
        worker.execute {
            val data = read(url, 256 * 1024)?.toString(Charsets.UTF_8) ?: return@execute
            val entries = try {
                if (!channel) catalogue(JSONArray(data))
                else {
                    val root = JSONObject(data)
                    catalogue(root.optJSONArray("sharedEmotes")) + catalogue(root.optJSONArray("channelEmotes"))
                }
            } catch (_: JSONException) {
                return@execute
            }
            main.post {
                if (!closed) {
                    if (channel) channelCodes = entries else codes = entries
                    changed()
                }
            }
        }
    }

    private fun read(url: String, limit: Int): ByteArray? = try {
        val request = Request.Builder().url(url).build()
        client.newCall(request).execute().use { response ->
            val source = response.body?.source()
            if (!response.isSuccessful || source == null || source.request(limit + 1L)) null
            else source.readByteArray()
        }
    } catch (_: IOException) {
        null
    }

    private fun decode(url: String, youtubeMotion: Boolean): ChatImage? {
        val data = read(url, 512 * 1024) ?: return null
        // YouTube supplies the artwork URL directly. Reuse the response for still fallback.
        if (youtubeMotion) decodeChatMotion(data)?.let { return it }
        val bounds = BitmapFactory.Options().apply { inJustDecodeBounds = true }
        BitmapFactory.decodeByteArray(data, 0, data.size, bounds)
        if (bounds.outWidth !in 1..512 || bounds.outHeight !in 1..512) return null
        bounds.inJustDecodeBounds = false
        while (maxOf(bounds.outWidth, bounds.outHeight) / bounds.inSampleSize.coerceAtLeast(1) > 128) {
            bounds.inSampleSize = bounds.inSampleSize.coerceAtLeast(1) * 2
        }
        return BitmapFactory.decodeByteArray(data, 0, data.size, bounds)?.let {
            ChatImage(BitmapDrawable(Resources.getSystem(), it), it.allocationByteCount)
        }
    }

    private fun animated(url: String, code: ChatEmote?, height: Int): ChatImage? {
        if (animations == null) return null
        if (code == null && twitchImage.matches(url)) {
            return read(url.replace("/static/", "/default/"), 512 * 1024)?.let(::decodeChatMotion)
        }
        if (code?.animated != true) return null
        for (tier in (if (height <= 28) 1 else 2) downTo 1) {
            val data = read(code.motion(tier) ?: break, 512 * 1024) ?: continue
            decodeChatMotion(data)?.let { return it }
        }
        return null
    }

    fun bind(label: android.widget.TextView) {
        animations?.bind(label)
    }

    private fun load(url: String, code: ChatEmote? = null, height: Int = 0, key: String = url,
                     youtubeMotion: Boolean = false) {
        if (closed || pending.size >= 12 || (retryAfter.get(key) ?: 0L) > SystemClock.elapsedRealtime() ||
            !pending.add(key)) return
        worker.execute {
            val frame = animated(url, code, height) ?: decode(url, youtubeMotion)
            main.post {
                if (!closed) {
                    pending.remove(key)
                    if (frame == null) retryAfter.put(key, SystemClock.elapsedRealtime() + 30_000L)
                    else images.put(key, frame)
                    if (!main.hasCallbacks(refresh)) main.postDelayed(refresh, 32L)
                }
            }
        }
    }

    private fun inlineImage(label: SpannableStringBuilder, start: Int, end: Int, url: String,
                            resources: Resources, height: Int, code: ChatEmote? = null, liveEmoji: Boolean = false) {
        // A badge and a live emoji may share a URL but require different drawables.
        val youtubeMotion = liveEmoji && !twitch && animations != null
        val key = if (youtubeMotion) "motion:$url" else url
        val image = images.get(key)?.drawable ?: return load(url, code, height, key, youtubeMotion)
        val glyph = if (image is BitmapDrawable) BitmapDrawable(resources, image.bitmap) else image
        val (w, h) = emoteBounds(glyph.intrinsicWidth, glyph.intrinsicHeight, height)
        glyph.setBounds(0, 0, w, h)
        label.setSpan(ImageSpan(glyph, DynamicDrawableSpan.ALIGN_CENTER), start, end, Spanned.SPAN_EXCLUSIVE_EXCLUSIVE)
    }

    // spec: docs/specs/twitch-chat.spec.md#badges
    fun acceptBadges(result: JSONObject) {
        if (closed || !twitch) return
        worker.execute {
            val rows = result.optJSONArray("rows")
            val entries = buildMap {
                if (rows != null) for (index in 0 until rows.length()) {
                    val item = rows.optJSONObject(index) ?: continue
                    val key = item.optString("set") + "/" + item.optString("version")
                    val badge = twitchBadge(key, item.optString("title"), item.optString("image")) ?: continue
                    put(key, badge)
                }
            }
            main.post {
                if (!closed) {
                    badges = entries
                    changed()
                }
            }
        }
    }

    // spec: docs/specs/twitch-chat.spec.md#badges
    fun appendBadges(label: SpannableStringBuilder, keys: JSONArray, resources: Resources, size: Int) {
        if (closed || !twitch || size <= 0) return
        for (index in 0 until keys.length()) {
            val key = keys.optString(index)
            val badge = badges?.get(key)
            if (badge == null && badges != null) continue
            val frame = badge?.let { (images.get(it.image)?.drawable as? BitmapDrawable)?.bitmap }
            if (badge != null && frame == null) {
                if ((retryAfter.get(badge.image) ?: 0L) > SystemClock.elapsedRealtime()) continue
                load(badge.image)
            }
            val icon = if (frame == null) ColorDrawable(android.graphics.Color.TRANSPARENT)
                else BitmapDrawable(resources, frame)
            icon.setBounds(0, 0, size, size)
            val span = ImageSpan(icon, DynamicDrawableSpan.ALIGN_CENTER)
            span.contentDescription = badge?.title ?: key.substringBefore('/')
            val from = label.length
            label.append('\uFFFC')
            label.setSpan(span, from, label.length, Spanned.SPAN_EXCLUSIVE_EXCLUSIVE)
            label.append(' ')
        }
    }

    fun native(label: SpannableStringBuilder, start: Int, end: Int, url: String, resources: Resources, height: Int,
               liveEmoji: Boolean) {
        if (closed || start < 0 || end <= start || end > label.length || height <= 0) return
        label.setSpan(NativeRange(), start, end, Spanned.SPAN_EXCLUSIVE_EXCLUSIVE)
        if (allowedChatImage(url, liveEmoji, twitch)) {
            inlineImage(label, start, end, url, resources, height, liveEmoji = liveEmoji)
        }
    }

    fun style(label: SpannableStringBuilder, start: Int, resources: Resources, height: Int) {
        val target = (height * 1.75f).roundToInt()
        betterTtvMatches(label, start, channelCodes, codes, sevenCodes) { from, end, code ->
            if (label.getSpans(from, end, NativeRange::class.java).isEmpty()) {
                inlineImage(label, from, end, code.still(target), resources, target, code)
            }
        }
    }

    fun close() {
        if (closed) return
        closed = true
        // Closing a pooled TLS socket can write a final record.
        client.dispatcher.executorService.execute {
            worker.shutdownNow()
            client.dispatcher.cancelAll()
            client.closePlayback()
        }
        main.removeCallbacks(refresh)
        animations?.close()
        images.evictAll()
    }
}
