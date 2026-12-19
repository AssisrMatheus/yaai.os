package os.yaai.tv

import android.app.Instrumentation
import android.content.Intent
import android.graphics.Bitmap
import android.graphics.Color
import android.os.SystemClock
import android.view.KeyEvent
import android.widget.TextView
import java.io.ByteArrayOutputStream
import org.json.JSONObject
import okhttp3.HttpUrl.Companion.toHttpUrl
import okhttp3.ResponseBody.Companion.toResponseBody

// screen: docs/screens/livestreams.screen.md
/** Deliberately deliver history after the first focused stream. No account or network required. */
internal fun Instrumentation.checkStreams(): android.app.Activity {
    checkStreamArtwork()
    checkTwitchPlaylists()
    val host = startActivitySync(Intent(targetContext, HomeActivity::class.java).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK))
    waitForIdleSync()
    val video = JSONObject().put("channel", "Orchard").put("live", true).put("views", "31 watching")
    val stream = JSONObject().put("author", "Orchard").put("source", "youtube").put("views", "31 watching")
    check(youtubeAudience(video) == "Orchard\u200331 watching")
    check(youtubeAudience(stream) == youtubeAudience(video))
    check(LiveBadge(host).label(null) == host.getString(R.string.live))
    checkNativeYoutubeFrames(host, true)
    checkNativeYoutubeFrames(host, false)
    lateinit var page: StreamsPage
    var played = ""
    fun waitFor(label: String, test: () -> Boolean) {
        val deadline = SystemClock.uptimeMillis() + 4000
        while (SystemClock.uptimeMillis() < deadline) {
            var ready = false
            runOnMainSync { ready = test() }
            if (ready) return
            SystemClock.sleep(20)
        }
        error("Missing $label")
    }
    fun key(code: Int) {
        runOnMainSync {
            check(page.key(KeyEvent(KeyEvent.ACTION_DOWN, code)))
            check(page.key(KeyEvent(KeyEvent.ACTION_UP, code)))
        }
        waitForIdleSync()
    }
    fun card(name: String) = waitFor(name) { host.currentFocus?.contentDescription?.startsWith(name) == true }
    fun channels(source: String) = List(12) { index ->
        JSONObject().put("title", "$source $index").put("source", source).put("id", index.toString())
            .put("author", "Channel $index").put("language", if (index % 2 == 0) "fr" else "en")
            .apply { if (source == "youtube") put("views", "$index watching") else put("viewers", 500 + index) }
    }
    runOnMainSync {
        page = StreamsPage(host, { 1.1f }, { false }, {}, {}, {}, { game ->
            page.submit("category:$game", channels("twitch"))
        }, { played = it.getString("title") })
        page.open(true)
        page.submit("following", channels("twitch"))
        page.submit("categories", List(10) { JSONObject().put("id", "$it").put("title", "Game $it") })
        page.finish()
    }
    try {
        waitFor("first row") { host.window.decorView.findViewsWithTextForStreams("twitch 0") }
        key(22)
        card("twitch 0")
        key(22)
        card("twitch 1")
        runOnMainSync { host.findViewById<android.view.View>(R.id.streams).requestFocusFromTouch() }
        runOnMainSync {
            page.submit("history", channels("youtube").onEach { it.put("title", "Old title") })
            page.submit("discovery", channels("youtube"))
        }
        waitFor("late shelf") { host.window.decorView.findViewsWithTextForStreams("youtube 0") }
        runOnMainSync { page.restore() }
        card("twitch 1")
        key(KeyEvent.KEYCODE_BUTTON_A)
        check(played == "twitch 1")
        key(19)
        card("youtube 1")
        waitFor("YouTube audience") { host.currentFocus?.contentDescription?.endsWith("1 watching") == true }
        key(KeyEvent.KEYCODE_BUTTON_A)
        check(played == "youtube 1")
        key(20)
        card("twitch 1")
        key(20)
        card("Game 1")
        key(KeyEvent.KEYCODE_BUTTON_A)
        waitFor("filters") { (host.currentFocus as? TextView)?.text == host.getString(R.string.live_language) }
        waitFor("results") { host.window.decorView.findViewsWithTextForStreams("twitch 0") }
        key(20)
        card("twitch 0")
        key(KeyEvent.KEYCODE_BUTTON_B)
        card("Game 1")
        runOnMainSync {
            page.submit("popular", listOf(JSONObject().put("source", "twitch").put("id", "99")
                .put("title", "YouTube  1").put("author", "Orchard").put("channel", "orchard"),
                JSONObject().put("source", "twitch").put("id", "100").put("title", "Other live")))
        }
        waitFor("additional broadcast") { host.window.decorView.findViewsWithTextForStreams("Other live") }
        key(19)
        key(19)
        card("youtube 1")
        played = ""
        key(23)
        waitFor("source picker") { !host.hasWindowFocus() }
        check(played.isEmpty())
        sendKeyDownUpSync(KeyEvent.KEYCODE_BACK)
        waitFor("cancel picker") { host.hasWindowFocus() }
        check(played.isEmpty())
        key(23)
        waitFor("source picker again") { !host.hasWindowFocus() }
        sendKeyDownUpSync(KeyEvent.KEYCODE_DPAD_DOWN)
        sendKeyDownUpSync(KeyEvent.KEYCODE_DPAD_CENTER)
        waitFor("Twitch choice") { played == "YouTube  1" }
        waitFor("return to live card") { host.hasWindowFocus() }
        key(23)
        waitFor("source picker for YouTube") { !host.hasWindowFocus() }
        sendKeyDownUpSync(KeyEvent.KEYCODE_DPAD_CENTER)
        waitFor("YouTube choice") { played == "youtube 1" }
    } finally {
        runOnMainSync { page.destroy() }
    }
    return host
}

private fun checkStreamArtwork() {
    val image = Bitmap.createBitmap(160, 120, Bitmap.Config.ARGB_8888)
    image.eraseColor(Color.BLACK)
    image.setPixels(IntArray(160 * 90) { Color.RED }, 0, 160, 0, 15, 160, 90)
    fun decode(host: String): Bitmap {
        val bytes = ByteArrayOutputStream()
        check(image.compress(Bitmap.CompressFormat.PNG, 100, bytes))
        return checkNotNull(streamBitmap(host, bytes.toByteArray()))
    }
    val preview = decode("i.ytimg.com")
    check(preview.width == 160 && preview.height == 90)
    check(preview.getPixel(0, 0) == Color.RED && preview.getPixel(159, 89) == Color.RED)
    check(decode("static-cdn.jtvnw.net").height == 120)
    image.eraseColor(Color.BLUE)
    image.setPixels(IntArray(160 * 90) { Color.RED }, 0, 160, 0, 15, 160, 90)
    val authored = decode("i.ytimg.com")
    check(authored.getPixel(80, 0) == Color.BLUE && authored.getPixel(80, 89) == Color.BLUE)
}

private fun android.view.View.findViewsWithTextForStreams(label: String): Boolean {
    val matches = arrayListOf<android.view.View>()
    findViewsWithText(matches, label, android.view.View.FIND_VIEWS_WITH_TEXT)
    return matches.any { it.isShown }
}

// spec: docs/specs/twitch.spec.md#playback
@androidx.annotation.OptIn(androidx.media3.common.util.UnstableApi::class)
private fun checkTwitchPlaylists() {
    val factory = LivePlaylists(true)
    val uri = android.net.Uri.parse("https://usher.ttvnw.net/api/channel/hls/sample.m3u8")
    val master = """
        #EXTM3U
        #EXT-X-STREAM-INF:BANDWIDTH=2000000,CODECS="avc1.4D401F,mp4a.40.2",RESOLUTION=1280x720,FRAME-RATE=60
        https://video-edge.ttvnw.net/live.m3u8
        #EXT-X-STREAM-INF:BANDWIDTH=160000,CODECS="mp4a.40.2"
        https://video-edge.ttvnw.net/audio.m3u8
    """.trimIndent()
    val parsed = factory.createPlaylistParser().parse(uri, master.byteInputStream())
    check(parsed is androidx.media3.exoplayer.hls.playlist.HlsMultivariantPlaylist && parsed.variants.size == 1)
    val media = "#EXTM3U\n#EXT-X-TARGETDURATION:2\n#EXTINF:2.0,live\nsegment.ts\n"
    val first = factory.createPlaylistParser(parsed, null).parse(uri, media.byteInputStream())
    check(first is androidx.media3.exoplayer.hls.playlist.HlsMediaPlaylist)
    val refresh = factory.createPlaylistParser(parsed, first)
    val ad = media.replace(",live", ",stitched-ad")
    check(refresh.parse(uri, ad.byteInputStream()) is androidx.media3.exoplayer.hls.playlist.HlsMediaPlaylist)
    fun clean(body: String): Boolean {
        val responses = ArrayDeque(listOf(master, body))
        val result = cleanBroadcast(uri) {
            androidx.media3.datasource.ByteArrayDataSource(responses.removeFirst().toByteArray())
        }
        check(responses.isEmpty())
        return result
    }
    check(clean(media))
    check(!clean(ad))
    check(!clean(media.replace("#EXTINF", "#EXT-X-DATERANGE:CLASS=\"twitch-stitched-ad\"\n#EXTINF")))
    check(!clean(media.replace("#EXTINF", "#EXT-X-CUE-OUT:30\n#EXTINF")))
    check(!clean(media + "#EXT-X-ENDLIST\n"))
    check(!clean("bad response"))
    val encrypted = media.replace("#EXTINF", "#EXT-X-KEY:METHOD=AES-128,URI=\"key\"\n#EXTINF")
    check(runCatching { refresh.parse(uri, encrypted.byteInputStream()) }.exceptionOrNull() is java.io.IOException)
    check(runCatching { LivePlaylists().createPlaylistParser().parse(uri, master.byteInputStream()) }
        .exceptionOrNull() is java.io.IOException)
}

// spec: docs/specs/twitch-chat.spec.md#emotes
/** Opt in with -e channelEmotes true. The public channel catalogue can change independently. */
internal fun Instrumentation.checkChannelEmotes(host: android.app.Activity) {
    try {
        checkEmoteFrames(host, null, "SourPls YoinkTime", setOf("SourPls", "YoinkTime"), "UCrPseYLGpNygVi34QpGNqpA")
        checkEmoteFrames(host, "22484632", "forsenCoomer doctorDance", setOf("doctorDance"))
        checkEmoteFrames(host, "40934651", "om catJAM jah LO", setOf("om", "catJAM", "jah"))
        checkEmoteFrames(host, "40934651", "om catJAM jah LO", emptySet())
    } finally {
        runOnMainSync { host.finish() }
    }
}

private fun Instrumentation.checkEmoteFrames(host: android.app.Activity, id: String?, codes: String,
                                              moving: Set<String>, youtube: String? = null) {
    checkFrames(host, codes, moving, { changed ->
        ChatEmotes(true, id, motion = moving.isNotEmpty(), youtubeChannel = youtube, changed = changed)
    }) { images, text -> images.style(text, 0, targetContext.resources, 24) }
}

// screen: docs/screens/youtube-playback-controls.screen.md#android-tv
private fun Instrumentation.checkNativeYoutubeFrames(host: android.app.Activity, motion: Boolean) {
    // Two opaque 1x1 frames alternate black and white every 150 ms.
    val gif = byteArrayOf(71, 73, 70, 56, 57, 97, 1, 0, 1, 0, -128, 0, 0, 0, 0, 0, -1, -1, -1) +
        listOf(68, 76).flatMap { pixel ->
            listOf(33, 249, 4, 0, 15, 0, 0, 0, 44, 0, 0, 0, 0, 1, 0, 1, 0, 0, 2, 2, pixel, 1, 0)
        }.map { it.toByte() }.toByteArray() + 59.toByte()
    val url = "https://yt3.ggpht.com/fixture"
    val client = okhttp3.OkHttpClient.Builder().addInterceptor { chain ->
        check(chain.request().url.toString() == url)
        okhttp3.Response.Builder().request(chain.request()).protocol(okhttp3.Protocol.HTTP_1_1)
            .code(200).message("OK").body(okhttp3.ResponseBody.create(null, gif)).build()
    }.build()
    val moving = if (motion) setOf("emoji") else emptySet()
    checkFrames(host, "badge emoji", moving, { changed ->
        ChatEmotes(false, motion = motion, client = client, changed = changed)
    }) { images, text ->
        images.native(text, 0, 5, url, targetContext.resources, 24, liveEmoji = false)
        images.native(text, 6, 11, url, targetContext.resources, 24, liveEmoji = true)
    }
}

private fun Instrumentation.checkFrames(
    host: android.app.Activity, codes: String, moving: Set<String>,
    create: (() -> Unit) -> ChatEmotes,
    style: (ChatEmotes, android.text.SpannableStringBuilder) -> Unit
) {
    val rendered = java.util.concurrent.CountDownLatch(1)
    lateinit var images: ChatEmotes
    lateinit var label: TextView
    val icons = mutableMapOf<String, android.graphics.drawable.Drawable>()
    runOnMainSync {
        label = TextView(host)
        host.addContentView(label, android.view.ViewGroup.LayoutParams(800, 100))
        fun render() {
            val text = android.text.SpannableStringBuilder("$codes catJam")
            style(images, text)
            label.text = text
            images.bind(label)
            for (span in text.getSpans(0, text.length, android.text.style.ImageSpan::class.java)) {
                icons[text.toString().substring(text.getSpanStart(span), text.getSpanEnd(span))] = span.drawable
            }
            if (icons.keys.containsAll(codes.split(' '))) rendered.countDown()
        }
        images = create(::render)
        render()
    }
    fun sample() = mutableMapOf<String, Bitmap>().also { frames ->
        runOnMainSync {
            icons.forEach { (name, icon) ->
                val image = Bitmap.createBitmap(128, 48, Bitmap.Config.ARGB_8888)
                icon.draw(android.graphics.Canvas(image))
                frames[name] = image
            }
        }
    }
    try {
        check(rendered.await(20, java.util.concurrent.TimeUnit.SECONDS)) { "Loaded ${sample().keys} for $codes" }
        val first = sample()
        check(first.keys == codes.split(' ').toSet())
        val changed = mutableSetOf<String>()
        repeat(14) {
            SystemClock.sleep(93)
            for ((name, image) in sample()) {
                if (!image.sameAs(first[name])) changed.add(name)
                val pixels = IntArray(image.width * image.height)
                image.getPixels(pixels, 0, image.width, 0, 0, image.width, image.height)
                check(pixels.any { Color.alpha(it) != 0 }) { "Blank $name" }
            }
        }
        check(changed.containsAll(moving) && "badge" !in changed && (moving.isNotEmpty() || changed.isEmpty())) { "Animated $changed for $codes" }
    } finally {
        runOnMainSync {
            images.close()
            (label.parent as android.view.ViewGroup).removeView(label)
        }
    }
    check(icons.values.filterIsInstance<android.graphics.drawable.AnimatedImageDrawable>().none { it.isRunning })
}

// spec: docs/specs/twitch.spec.md#playback
@androidx.annotation.OptIn(androidx.media3.common.util.UnstableApi::class)
internal fun Instrumentation.checkTwitchLive(channel: String, simulate: Boolean, stall: Boolean, reject: Boolean): android.os.Bundle {
    System.loadLibrary("yaai_tv")
    checkTwitchPlaylists()
    val account = TwitchAccount({ error("Unexpected credential access") }, "")
    val host = startActivitySync(Intent(targetContext, VisionGallery::class.java)
        .putExtra("case", "playback").addFlags(Intent.FLAG_ACTIVITY_NEW_TASK))
    val probes = java.util.concurrent.atomic.AtomicInteger()
    var player: VideoSurface? = null
    try {
        val plans = java.util.concurrent.ArrayBlockingQueue<JSONObject>(1)
        account.playback(channel) { plans.offer(it) }
        val plan = requireNotNull(plans.poll(12, java.util.concurrent.TimeUnit.SECONDS))
        val address = plan.getString("video")
        val fallbacks = java.util.concurrent.atomic.AtomicInteger()
        val attempted = java.util.concurrent.atomic.AtomicBoolean()
        val primaryPlaylists = java.util.concurrent.ConcurrentHashMap.newKeySet<String>()
        var ready = false
        var rebuffers = 0
        var switches = 0
        var primaryProgress = 0L
        val primary = address.toHttpUrl()
        val fixture = run {
            val client = okhttp3.OkHttpClient.Builder().addInterceptor { chain ->
                val request = chain.request()
                if (stall && request.url.host == primary.host && request.url != primary && attempted.compareAndSet(false, true)) {
                    SystemClock.sleep(13_000)
                    if (chain.call().isCanceled()) throw java.io.IOException("Replacement cancelled")
                }
                val response = chain.proceed(request)
                if (!simulate) return@addInterceptor response
                if (request.url == primary) {
                    response.peekBody(1_048_576).string().lineSequence()
                        .filter { it.startsWith("https://") }.forEach { primaryPlaylists.add(it.trim()) }
                    return@addInterceptor response
                }
                if (request.url.toString() !in primaryPlaylists) return@addInterceptor response
                val body = response.peekBody(1_048_577).string()
                if (!body.contains("#EXTINF:") || body.length > 1_048_576) return@addInterceptor response
                response.close()
                val marked = body.replaceFirst("#EXTINF:", "#EXT-X-CUE-OUT:30\n#EXTINF:")
                response.newBuilder().removeHeader("Content-Length").body(marked.toResponseBody()).build()
            }.build()
            transport(client, primary, emptyMap(), null, twitch = true)
        }
        runOnMainSync {
            player = VideoSurface(host, host.findViewById(R.id.picture), null, 0, "twitch", "",
                specimenSource = fixture, alternative = { login, ios ->
                    if (ios) fallbacks.incrementAndGet() else probes.incrementAndGet()
                    if (reject) null else account.alternative(login, ios)
                }) { state ->
                    if (state == "ready") ready = true
                    if (ready && state == "buffering") rebuffers++
                }
            player?.open(address, null, emptyMap(), 0, broadcast = true)
        }
        val deadline = SystemClock.uptimeMillis() + 40_000
        var previous = -1L
        var advanced = 0L
        while (SystemClock.uptimeMillis() < deadline) {
            var position = -1L
            runOnMainSync {
                player?.let {
                    switches = it.twitchSwitches
                    if (it.playing && it.live && it.videoFormat != null) position = it.positionMs
                }
            }
            if (previous >= 0 && position > previous) {
                val delta = (position - previous).coerceAtMost(250)
                if (switches == 0) primaryProgress += delta else advanced += delta
            }
            previous = position
            val done = when {
                reject -> fallbacks.get() == 1 && switches == 0 && primaryProgress >= 5000
                stall -> attempted.get() && fallbacks.get() == 1 && primaryProgress >= 5000 && advanced >= 5000
                simulate -> advanced >= 5000 && fallbacks.get() == 0
                else -> advanced >= 5000 || (probes.get() == 0 && primaryProgress >= 5000)
            }
            if (done) return android.os.Bundle().apply {
                check(rebuffers == 0 && probes.get() <= 1 && fallbacks.get() <= probes.get())
                putString("twitch", "passed")
                putInt("probes", probes.get())
                putInt("switches", switches)
                putInt("fallbacks", fallbacks.get())
                putInt("rebuffers", rebuffers)
                putLong("primaryMs", primaryProgress)
            }
            SystemClock.sleep(200)
        }
        error("Live playback did not advance")
    } finally {
        runOnMainSync {
            player?.release()
            account.destroy()
            host.finish()
        }
    }
}
