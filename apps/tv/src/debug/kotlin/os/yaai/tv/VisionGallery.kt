package os.yaai.tv

import android.app.Activity
import android.app.AlertDialog
import android.os.Bundle
import android.view.KeyEvent
import android.widget.Button
import android.widget.TextView

// screen: docs/screens/vision-gallery.screen.md
internal class VisionGallery : Activity() {
    private val specimen by lazy {
        val requested = intent.getStringExtra("locale")?.let(java.util.Locale::forLanguageTag)
            ?: resources.configuration.locales[0]
        android.view.ContextThemeWrapper(this, R.style.vision).apply {
            applyOverrideConfiguration(tvConfiguration(this@VisionGallery, requested))
        }
    }
    private var strip: PlayerStrip? = null
    private var playing = false
    private var selected = 1


    override fun onCreate(state: Bundle?) {
        super.onCreate(state)
        when (val example = intent.getStringExtra("case")) {
            "settings" -> settings()
            "music", "playback" -> transport(example == "music")
            else -> navigation(example == "choices")
        }
    }

    private var stack: ViewerSettings? = null
    private val worker = java.util.concurrent.Executors.newSingleThreadExecutor()

    // screen: docs/screens/tv-settings.screen.md
    private fun settings() {
        navigation(false)
        val prefs = org.json.JSONObject("""{
            "scale":100,"columns":5,"reduced_motion":false,"liquid_glass":true,
            "speed":100,"captions":false,"subtitle_language":"","subtitle_scale":100,
            "dearrow":false,"sponsorblock":false,"categories":[]
        }""")
        for (key in listOf("resume", "youtube", "subscriptions", "later", "recent", "watched", "music")) {
            prefs.getJSONArray("categories").put(org.json.JSONObject().put("key", key).put("visible", key != "watched"))
        }
        stack = ViewerSettings(this, {}, {}, {}, ::finish, worker, specimen) { _, done -> done(true) }
        stack?.show("Nara", prefs)
    }

    // screen: docs/screens/tv-home.screen.md
    private fun navigation(open: Boolean) {
        setContentView(layoutInflater.cloneInContext(specimen).inflate(R.layout.home, findViewById(android.R.id.content), false))
        val bar = findViewById<NavigationBar>(R.id.navigation)
        bar.glass = !intent.getBooleanExtra("opaque", false)
        findViewById<TextView>(R.id.status).setText(R.string.settings)
        for (index in 0 until bar.childCount) {
            val button = bar.getChildAt(index) as? Button ?: continue
            button.setOnFocusChangeListener { view, focused -> view.isSelected = focused }
            button.setOnClickListener { choices() }
        }
        findViewById<Button>(R.id.feed).requestFocusFromTouch()
        if (open) bar.post { if (!isFinishing && !isDestroyed) choices() }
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
    private fun transport(music: Boolean) {
        val layer = layoutInflater.cloneInContext(specimen).inflate(R.layout.playback, findViewById(android.R.id.content), false)
        setContentView(layer)
        val title = layer.findViewById<TextView>(R.id.videoTitle)
        if (music) {
            val recording = org.json.JSONObject().put("artist", "Nara")
                .put("title", "Last train to Montréal").put("album", "夜の街")
            NowPlaying(layer).show(recording, mainExecutor)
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
        }, {}, intent.getIntExtra("scale", 100).coerceIn(90, 110) / 100f)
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
        worker.shutdownNow()
        strip?.dismiss()
        super.onDestroy()
    }
}
