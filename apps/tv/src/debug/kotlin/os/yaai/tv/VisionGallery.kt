package os.yaai.tv

import android.app.Activity
import android.app.AlertDialog
import android.graphics.Bitmap
import android.graphics.Canvas
import android.graphics.Color
import android.graphics.Paint
import android.os.Bundle
import android.util.TypedValue
import android.view.KeyEvent
import android.view.View
import android.widget.Button
import android.widget.TextView

// screen: docs/screens/vision-gallery.screen.md
@androidx.annotation.OptIn(androidx.media3.common.util.UnstableApi::class)
internal class VisionGallery : Activity() {
    private val specimen by lazy {
        val requested = intent.getStringExtra("locale")?.let(java.util.Locale::forLanguageTag)
            ?: resources.configuration.locales[0]
        android.view.ContextThemeWrapper(this, R.style.vision).apply {
            applyOverrideConfiguration(tvConfiguration(this@VisionGallery, requested))
        }
    }
    private var strip: PlayerStrip? = null
    private var discussion: Discussion? = null
    private var playing = false
    private var selected = 1
    private val percent by lazy { intent.getIntExtra("scale", 100).coerceIn(90, 110) }
    private val opaque by lazy { intent.getBooleanExtra("opaque", false) || intent.getStringExtra("material") == "opaque" }
    private val reduced by lazy { intent.getBooleanExtra("reduced", false) }
    private var test: LensTest? = null

    override fun onCreate(state: Bundle?) {
        super.onCreate(state)
        val color = ViewerColor.entries.firstOrNull { it.key == intent.getStringExtra("primary") } ?: ViewerColor.SEA
        theme.applyStyle(color.style, true)
        specimen.theme.applyStyle(color.style, true)
        specimen.theme.applyStyle(if (opaque) R.style.SolidSheets else R.style.GlassSheets, true)
        when (val example = intent.getStringExtra("case")) {
            "outage" -> outage()
            "settings" -> settings()
            "lens" -> lens()
            "loading", "collection-loading" -> {
                navigation(false)
                val home = example == "loading"
                val sidebar = CollectionSidebar(findViewById(R.id.collection_pane))
                // screen: docs/screens/youtube-home.screen.md#tv-collections
                if (!home) sidebar.show((youtubeSections + R.string.yt_disconnect).map { specimen.getString(it) },
                    youtubeSections.indexOf(R.string.yt_later), percent / 100f, !reduced) {}
                findViewById<TextView>(R.id.status).apply {
                    if (home) alpha = 0f else setText(R.string.yt_later)
                }
                findViewById<LoadingScene>(R.id.initial_load).apply {
                    if (!home) translationY = 46 * resources.displayMetrics.density
                    show(if (home) LoadingScene.Layout.HOME else LoadingScene.Layout.GRID,
                        mediaColumns(intent.getIntExtra("density", 5), !home), percent / 100f, sidebar.width)
                }
            }
            "shelf-loading", "shelf-empty", "shelf-error" -> {
                transport(false)
                findViewById<View>(R.id.strip).visibility = View.INVISIBLE
                val rows = layoutInflater.cloneInContext(specimen).inflate(R.layout.playback_shelf,
                    findViewById(android.R.id.content), false)
                val shelf = PlaybackChoices(rows, true, percent / 100f, { _, _ -> }, { _, _ -> }) {}
                if (example != "shelf-loading") {
                    shelf.queue(emptyList(), null, example == "shelf-error")
                    shelf.related(emptyList(), example == "shelf-error")
                }
                AlertDialog.Builder(specimen).setView(rows).setOnDismissListener { finish() }
                    .show().window?.placePlaybackShelf()
            }
            "buffering" -> {
                transport(false)
                findViewById<TextView>(R.id.feedback).setText(R.string.buffering)
                findViewById<PlaybackWait>(R.id.playback_wait).pending(!reduced)
            }
            "comments" -> comments()
            "music", "playback", "lyrics" -> transport(example != "playback", example == "lyrics")
            else -> navigation(example == "choices")
        }
    }

    private fun comments() {
        transport(false)
        val layer = findViewById<android.view.ViewGroup>(android.R.id.content).getChildAt(0)
        val panel = Discussion(this) { action, _, ticket, _ ->
            val response = when (action) {
                20 -> """{"rows":[
                    {"author":"@northstar","published":"2 hours ago","body":"That last shot of Montréal ✨ How early did you get there?","vote":true,"replies":true},
                    {"author":"@sora","published":"3 hours ago","body":"🌙 🚆 💙","vote":false},
                    {"author":"@pines","published":"yesterday","body":"I used to take this train every Friday. The sound of the doors took me right back.","vote":true},
                    {"author":"@luna","body":"Quelle lumière ! 😍"}
                ]}"""
                22 -> """{"rows":[{"author":"@luna","published":"1 hour ago","body":"Just before sunrise ☀️","vote":true}]}"""
                else -> """{"liked":true}"""
            }
            layer.post { discussion?.receive(ticket, action, org.json.JSONObject(response)) }
        }
        discussion = panel
        layer.post { discussion?.open("sample", layer, scale = percent / 100f, motion = !reduced) { finish() } }
    }

    private var player: VideoSurface? = null
    private var clock: PlaybackClock? = null
    private fun outage() {
        val layer = layoutInflater.cloneInContext(specimen).inflate(R.layout.playback, findViewById(android.R.id.content), false)
        setContentView(layer)
        val source = OutageSource()
        val title = layer.findViewById<TextView>(R.id.videoTitle)
        val status = layer.findViewById<TextView>(R.id.feedback)
        status.visibility = View.VISIBLE
        val media = VideoSurface(this, layer.findViewById(R.id.picture), null, 0, "", "", source) { state ->
            status.text = state
        }
        player = media
        strip = PlayerStrip(layer, {
            media.toggle()
            strip?.show(listOf(if (media.autoplay) R.string.pause else R.string.play))
        }, {}, percent / 100f)
        strip?.show(listOf(R.string.pause))
        media.open("https://fixture.invalid/silence.wav", null, emptyMap(), 0)
        clock = PlaybackClock(layer) { player }.also { it.refresh() }
        layer.post(object : Runnable {
            override fun run() {
                if (player !== media) return
                title.text = source.status
                layer.postDelayed(this, 250)
            }
        })
    }

    override fun onStop() {
        discussion?.close()
        discussion = null
        if (player != null) {
            clock?.stop()
            player?.release()
            player = null
            finish()
        }
        super.onStop()
    }

    private var stack: ViewerSettings? = null
    private val worker = java.util.concurrent.Executors.newSingleThreadExecutor()

    // screen: docs/screens/tv-settings.screen.md
    private fun settings() {
        navigation(false)
        val prefs = org.json.JSONObject("""{
            "scale":$percent,"columns":5,"reduced_motion":$reduced,"liquid_glass":${!opaque},
            "speed":100,"captions":false,"subtitle_language":"","subtitle_scale":100,
            "dearrow":false,"sponsorblock":false,"categories":[]
        }""")
        prefs.put("primary_color", intent.getStringExtra("primary") ?: ViewerColor.SEA.key)
        for (key in listOf("resume", "youtube", "subscriptions", "later", "recent", "watched", "music")) {
            prefs.getJSONArray("categories").put(org.json.JSONObject().put("key", key).put("visible", key != "watched"))
        }
        stack = ViewerSettings(this, {}, {}, {}, { _, _ -> }, ::finish, worker, specimen, { _, done -> done(true) }) { _, done -> done(true) }
        stack?.show("Nara", prefs)
    }

    // screen: docs/screens/tv-home.screen.md
    private fun navigation(open: Boolean) {
        setContentView(layoutInflater.cloneInContext(specimen).inflate(R.layout.home, findViewById(android.R.id.content), false))
        val bar = findViewById<NavigationBar>(R.id.navigation)
        bar.glass = !opaque
        findViewById<TextView>(R.id.viewer_name).text = "Nara"
        for (id in listOf(R.id.viewer_name, R.id.local_time)) {
            val label = findViewById<TextView>(id)
            label.setTextSize(TypedValue.COMPLEX_UNIT_PX, label.textSize * percent / 100f)
        }
        findViewById<TextView>(R.id.status).setText(R.string.settings)
        for (index in 0 until bar.childCount) {
            val button = bar.getChildAt(index) as? Button ?: continue
            button.setTextSize(TypedValue.COMPLEX_UNIT_PX, button.textSize * percent / 100f)
            button.setOnFocusChangeListener { view, focused -> view.isSelected = focused }
            button.setOnClickListener { choices() }
        }
        findViewById<Button>(R.id.feed).requestFocusFromTouch()
        if (open) bar.post { if (!isFinishing && !isDestroyed) choices() }
    }

    private fun lens() {
        navigation(false)
        findViewById<TextView>(R.id.status).visibility = View.GONE
        val bar = findViewById<NavigationBar>(R.id.navigation)
        val backdrop = findViewById<HomeBackdrop>(R.id.backdrop)
        val pan = intent.getBooleanExtra("moving", false) && !reduced
        val refract = intent.getStringExtra("material") != "flat"
        val sample = !opaque
        val width = if (intent.getIntExtra("sampleWidth", 48) == 96) 96 else 48
        val smooth = intent.getBooleanExtra("smooth", false)
        worker.execute {
            val chart = lensChart()
            val retained = if (sample) diffuse(chart, width).let { if (smooth) softenChart(it) else it } else null
            runOnUiThread {
                if (isFinishing || isDestroyed) return@runOnUiThread
                backdrop.show(chart, wide = true, motion = false)
                bar.sample(retained, refract)
                test = LensTest(bar, backdrop, retained, refract, pan)
                if (hasWindowFocus()) test?.start()
            }
        }
    }

    override fun onWindowFocusChanged(hasFocus: Boolean) {
        super.onWindowFocusChanged(hasFocus)
        if (hasFocus) test?.start() else test?.stop()
    }

    private fun choices() {
        val sizes = java.text.NumberFormat.getPercentInstance(specimen.resources.configuration.locales[0])
        val labels = listOf(90, 100, 110).map { sizes.format(it / 100.0) }
        AlertDialog.Builder(specimen).setTitle(R.string.interface_size)
            .checkedChoices(labels.toTypedArray(), selected) { dialog, index ->
                selected = index
                dialog.dismiss()
            }.show().listView.restoreRow(selected)
    }

    // screen: docs/screens/now-playing.screen.md
    // screen: docs/screens/youtube-playback-controls.screen.md#android-tv
    private fun transport(music: Boolean, lyrics: Boolean = false) {
        val layer = layoutInflater.cloneInContext(specimen).inflate(R.layout.playback, findViewById(android.R.id.content), false)
        setContentView(layer)
        val title = layer.findViewById<TextView>(R.id.videoTitle)
        if (music) {
            val recording = org.json.JSONObject().put("artist", "Nara")
                .put("title", "Last train to Montréal").put("album", "夜の街")
            val audio = NowPlaying(layer, !reduced)
            audio.show(recording, mainExecutor)
            if (lyrics) {
                audio.toggleLyrics()
                val phrases = listOf("Night settles over the river", "Through the glass we see the morning",
                    "Lights are fading one by one", "Daylight finds us on the train")
                fun showCue(index: Int) {
                    val text = phrases[index]
                    audio.renderCue(org.json.JSONObject().put("text", text).put("cue", index)
                        .put("previous", phrases[index - 1]).put("next", phrases[index + 1])
                        .put("word", org.json.JSONArray().put(0).put(text.indexOf(' '))).put("progress", 0.45))
                }
                showCue(1)
                layer.postDelayed({ if (layer.isAttachedToWindow) showCue(2) }, 3000)
            }
        } else title.text = "Une nuit à Montréal  夜の街  A walk through the old city"
        layer.findViewById<PlaybackTimeline>(R.id.timeline).apply {
            max = 240000
            progress = 75000
            secondaryProgress = 118000
            if (!music) bands = listOf(SponsorBand(18000.0, 32000.0, null),
                SponsorBand(96000.0, 108000.0, 240000.0), SponsorBand(177000.0, 197000.0, null))
        }
        layer.findViewById<TextView>(R.id.clock).text = specimen.getString(R.string.time_pair, "01:15", "04:00")
        strip = PlayerStrip(layer, { action ->
            if (action == R.string.queue) AlertDialog.Builder(specimen).setTitle(R.string.queue).setMessage(R.string.queue_empty).show()
            else {
                playing = !playing
                renderActions()
            }
        }, {}, percent / 100f)
        renderActions()
    }

    private fun renderActions() {
        strip?.show(listOf(if (playing) R.string.pause else R.string.play, R.string.queue))
    }

    override fun dispatchKeyEvent(event: KeyEvent): Boolean {
        if (stack?.visible == true && event.keyCode in listOf(KeyEvent.KEYCODE_BACK, KeyEvent.KEYCODE_DPAD_LEFT)) {
            if (event.action == KeyEvent.ACTION_DOWN && event.repeatCount == 0) stack?.returnToParent()
            return true
        }
        val controls = strip ?: return super.dispatchKeyEvent(event)
        val direction = when (event.keyCode) {
            KeyEvent.KEYCODE_DPAD_LEFT -> -1
            KeyEvent.KEYCODE_DPAD_RIGHT -> 1
            else -> return super.dispatchKeyEvent(event)
        }
        if (event.action == KeyEvent.ACTION_DOWN) controls.move(direction)
        return true
    }

    override fun onDestroy() {
        test?.stop()
        test = null
        worker.shutdownNow()
        strip?.dismiss()
        super.onDestroy()
    }
}

// screen: docs/screens/vision-gallery.screen.md
// Repaint both views for matched frame counts, including a static control workload.
private class LensTest(
    private val bar: NavigationBar,
    private val backdrop: HomeBackdrop,
    private val sample: Bitmap?,
    private val refract: Boolean,
    private val moving: Boolean
) : Runnable {
    private var frame = 0

    fun start() {
        stop()
        bar.postOnAnimation(this)
    }

    fun stop() {
        bar.removeCallbacks(this)
    }

    override fun run() {
        if (!bar.hasWindowFocus()) return
        if (moving) {
            val shift = (1 - kotlin.math.cos(frame * Math.PI / 90)).toFloat() * backdrop.width * 0.06f
            backdrop.translationX = shift
            bar.sample(sample, refract, shift)
            frame = (frame + 1) % 180
        }
        backdrop.invalidate()
        bar.invalidate()
        bar.postOnAnimation(this)
    }
}

// Synthetic input, never a replacement for the production navigation or its rendering.
private fun lensChart(): Bitmap {
    val bitmap = Bitmap.createBitmap(768, 432, Bitmap.Config.ARGB_8888)
    val chart = Canvas(bitmap)
    val paint = Paint(Paint.ANTI_ALIAS_FLAG)
    val patches = intArrayOf(Color.BLACK, 0xFF1D54BC.toInt(), 0xFFFF8630.toInt(), Color.WHITE,
        0xFF461B50.toInt(), 0xFF0C846E.toInt(), 0xFFDE224C.toInt(), Color.BLACK)
    for ((index, color) in patches.withIndex()) {
        paint.color = color
        chart.drawRect(index * 96f, 0f, (index + 1) * 96f, 432f, paint)
    }
    paint.strokeWidth = 5f
    for (x in 0..864 step 32) {
        paint.color = if (x % 64 == 0) Color.WHITE else Color.BLACK
        chart.drawLine(x.toFloat(), 0f, x - 96f, 432f, paint)
    }
    return bitmap
}

// Fixed three-tap reference for the opaque synthetic chart. Only runs on the fixture worker.
private fun softenChart(image: Bitmap): Bitmap {
    val width = image.width
    val height = image.height
    val pixels = IntArray(width * height)
    val rows = IntArray(pixels.size)
    image.getPixels(pixels, 0, width, 0, 0, width, height)
    fun average(a: Int, b: Int, c: Int): Int = (a + 2 * b + c + 2) / 4
    fun filter(a: Int, b: Int, c: Int) = Color.rgb(
        average(Color.red(a), Color.red(b), Color.red(c)),
        average(Color.green(a), Color.green(b), Color.green(c)),
        average(Color.blue(a), Color.blue(b), Color.blue(c))
    )
    for (y in 0 until height) {
        val start = y * width
        for (i in start until start + width) {
            rows[i] = filter(pixels[maxOf(start, i - 1)], pixels[i], pixels[minOf(start + width - 1, i + 1)])
        }
    }
    for (i in rows.indices) {
        val above = if (i < width) i else i - width
        val below = if (i >= rows.size - width) i else i + width
        pixels[i] = filter(rows[above], rows[i], rows[below])
    }
    return Bitmap.createBitmap(pixels, width, height, Bitmap.Config.ARGB_8888)
}
