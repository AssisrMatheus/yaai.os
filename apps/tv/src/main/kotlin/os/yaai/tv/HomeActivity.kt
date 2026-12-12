package os.yaai.tv

import android.app.Activity
import android.view.View
import android.view.ViewGroup
import android.widget.SeekBar
import android.os.SystemClock
import android.text.format.DateUtils
import android.media.AudioManager
import android.content.ComponentName
import android.content.Intent
import android.graphics.drawable.Drawable
import android.icu.text.MessageFormat
import android.os.Bundle
import android.provider.Settings
import android.view.KeyEvent
import android.widget.Button
import android.widget.GridLayout
import android.widget.EditText
import android.view.inputmethod.EditorInfo
import android.widget.TextView
import java.util.concurrent.Executors
import java.util.concurrent.LinkedBlockingQueue
import android.graphics.BitmapFactory
import android.graphics.drawable.BitmapDrawable
import android.app.AlertDialog
import android.content.pm.ApplicationInfo
import java.io.File
import org.json.JSONObject

// Native surface and lifecycle bridge. Rust owns the selection and command decisions.
// screen: docs/screens/tv-home.screen.md
@androidx.annotation.OptIn(androidx.media3.common.util.UnstableApi::class)
class HomeActivity : Activity() {
    private external fun input(current: Int, active: Int, count: Int, key: Int, index: Int, restored: Int): Long

    private data class Tile(val component: ComponentName, val label: String, val icon: Drawable)
    private val worker = Executors.newSingleThreadExecutor()
    @Volatile private var request = 0L
    private var tiles = emptyList<Tile>()
    private var original: ComponentName? = null
    private lateinit var controls: List<Button>
    private lateinit var status: TextView
    private var selected = 0

    override fun onCreate(state: Bundle?) {
        super.onCreate(state)
        System.loadLibrary("yaai_tv")
        setContentView(R.layout.home)
        controls = listOf(R.id.apps, R.id.youtube, R.id.settings, R.id.original).map { findViewById<Button>(it) }
        controls.forEachIndexed { index, button ->
            button.setOnClickListener { send(-1, index) }
        }
        status = findViewById(R.id.status)
        send(-3)
    }

    override fun onNewIntent(intent: Intent) {
        super.onNewIntent(intent)
        closeVideo()
        dialog?.dismiss()
        resetGrid()
        active = 0
        request++
        discover()
        send(-3)
    }

    override fun onResume() {
        super.onResume()
        if (active == 0) discover()
    }

    override fun onStop() {
        closeVideo()
        super.onStop()
    }

    override fun onDestroy() {
        request++
        worker.shutdownNow()
        actions.clear()
        actions.offer(Action(-1, 0, 0))
        accountWorker.shutdown()
        artwork.shutdownNow()
        resolver.shutdownNow()
        super.onDestroy()
    }

    override fun dispatchKeyEvent(event: KeyEvent): Boolean {
        val key = event.keyCode
        if (videoLayer != null) {
            if (key !in 19..23 && key != 4 && key != 66 && key != 85) return super.dispatchKeyEvent(event)
            if (event.action == KeyEvent.ACTION_DOWN && (event.repeatCount == 0 || key in 19..22)) control(key)
            return true
        }
        if (key == KeyEvent.KEYCODE_SEARCH && active == 1 && started) {
            if (event.action == KeyEvent.ACTION_DOWN && event.repeatCount == 0) search()
            return true
        }
        if (key != KeyEvent.KEYCODE_BACK && key !in 19..23 && key != KeyEvent.KEYCODE_ENTER) {
            return super.dispatchKeyEvent(event)
        }
        if (event.action == KeyEvent.ACTION_DOWN && (event.repeatCount == 0 || key in 19..22)) send(key)
        return true
    }

    private fun send(key: Int, index: Int = -1, restored: Int = -1) {
        if (key == KeyEvent.KEYCODE_BACK && selected == 1 && active == 1 && section != 0) {
            openFeed()
            return
        }
        val result = input(selected, active, controls.size - 4, key, index, restored)
        controls.getOrNull(selected)?.isSelected = false
        selected = result.toInt()
        controls[selected].apply {
            isSelected = true
            requestFocus()
        }
        when ((result ushr 32).toInt()) {
            1 -> { if (active != 0) resetGrid(); active = 0; discover() }
            2 -> launch(Intent(Settings.ACTION_SETTINGS))
            3 -> launch(original?.let { Intent.makeMainActivity(it) })
            5 -> if (active == 1 && started) collections() else openFeed()
            4 -> if (active == 1) {
                if (controls[selected].id == R.id.more) submit(5, section)
                else submit(1, selected - 4)
            } else launch(tiles.getOrNull(selected - 4)?.let { Intent.makeMainActivity(it.component) })
        }
    }

    private fun message(id: Int): String =
        MessageFormat(getString(id), resources.configuration.locales[0]).format(emptyArray<Any>())

    private fun launch(target: Intent?) {
        if (target == null || runCatching { startActivity(target) }.isFailure) {
            status.text = message(R.string.unavailable)
        }
    }

    private fun discover() {
        val ticket = ++request
        if (tiles.isEmpty()) status.text = message(R.string.loading)
        worker.execute {
            val snapshot = runCatching {
                val home = Intent(Intent.ACTION_MAIN).addCategory(Intent.CATEGORY_HOME)
                val manager = packageManager
                val previous = manager.queryIntentActivities(home, 0)
                    .map { it.activityInfo }
                    .firstOrNull { it.packageName != packageName && it.exported }
                    ?.let { ComponentName(it.packageName, it.name) }
                val apps = Intent(Intent.ACTION_MAIN).addCategory(Intent.CATEGORY_LEANBACK_LAUNCHER)
                val entries = manager.queryIntentActivities(apps, 0)
                    .filter { it.activityInfo.packageName != packageName && it.activityInfo.exported }
                    .distinctBy { it.activityInfo.packageName }
                    .map {
                        Tile(ComponentName(it.activityInfo.packageName, it.activityInfo.name),
                            it.loadLabel(manager).toString(), it.loadIcon(manager))
                    }.sortedBy { it.label.lowercase() }
                previous to entries
            }
            runOnUiThread {
                if (ticket == request && !isDestroyed) {
                    snapshot.onSuccess { (previous, entries) ->
                        original = previous
                        bind(entries)
                    }.onFailure { status.text = message(R.string.failed) }
                }
            }
        }
    }

    private fun bind(entries: List<Tile>) {
        val old = tiles.getOrNull(selected - 4)?.component?.packageName
        val restored = entries.indexOfFirst { it.component.packageName == old }
        val grid = findViewById<GridLayout>(R.id.grid)
        grid.removeAllViews()
        val buttons = entries.mapIndexed { index, entry ->
            val button = layoutInflater.inflate(R.layout.tile, grid, false) as Button
            val size = (resources.displayMetrics.density * 56).toInt()
            entry.icon.setBounds(0, 0, size, size)
            button.setCompoundDrawables(null, entry.icon, null, null)
            button.text = entry.label
            button.setOnClickListener { send(-1, index + 4) }
            grid.addView(button)
            button
        }
        controls = controls.take(4) + buttons
        status.text = message(if (entries.isEmpty()) R.string.empty else R.string.installed)
        send(-2, entries.size, restored)
        tiles = entries
    }

    // screen: docs/screens/youtube-home.screen.md
    private external fun account(data: String)
    private external fun thumbnail(url: String): ByteArray?
    private val accountWorker = Executors.newSingleThreadExecutor()
    private val artwork = Executors.newFixedThreadPool(3)
    private data class Action(val kind: Int, val index: Int, val generation: Long, val term: String = "")
    private val actions = LinkedBlockingQueue<Action>()
    private lateinit var current: Action
    private var active = 0
    private var started = false
    private var busy = false
    private var dialog: AlertDialog? = null

    private fun nextAction(): Int {
        current = actions.take()
        return current.kind
    }

    private fun itemIndex() = current.index
    private fun itemQuery() = current.term
    private var section = 0
    private var term = ""
    private val sections = listOf(R.string.yt_home, R.string.yt_subscriptions, R.string.yt_later,
        R.string.yt_history, R.string.yt_liked, R.string.yt_search)

    private fun collections() {
        dialog = AlertDialog.Builder(this).setTitle(R.string.yt_collections)
            .setItems(sections.map { message(it) }.toTypedArray()) { _, index ->
                if (index == sections.lastIndex) search() else openFeed(index)
            }.show()
    }

    private fun search() {
        val field = EditText(this).apply {
            setSingleLine()
            hint = message(R.string.yt_search)
            imeOptions = EditorInfo.IME_ACTION_SEARCH or EditorInfo.IME_FLAG_NO_PERSONALIZED_LEARNING
            setText(term)
            selectAll()
        }
        val prompt = AlertDialog.Builder(this).setView(field).setPositiveButton(R.string.yt_search, null)
            .setNegativeButton(R.string.cancel, null).show()
        dialog = prompt
        val submitSearch = {
            val query = field.text.toString().trim()
            if (query.isNotEmpty()) {
                prompt.dismiss()
                openFeed(sections.lastIndex, query)
            }
        }
        prompt.getButton(AlertDialog.BUTTON_POSITIVE).setOnClickListener { submitSearch() }
        field.setOnEditorActionListener { _, action, _ ->
            if (action == EditorInfo.IME_ACTION_SEARCH) { submitSearch(); true } else false
        }
        field.requestFocus()
    }

    private fun resetGrid() {
        controls = controls.take(4)
        findViewById<GridLayout>(R.id.grid).removeAllViews()
        actions.clear()
        busy = false
    }

    private fun submit(kind: Int, index: Int) {
        if (busy) return
        busy = true
        if (kind == 5) status.text = message(R.string.yt_loading)
        actions.offer(Action(kind, index, request, term))
    }

    private fun openFeed(index: Int = 0, query: String = "") {
        request++
        active = 1
        section = index
        term = query
        resetGrid()
        controls.getOrNull(selected)?.isSelected = false
        selected = 1
        controls[selected].isSelected = true
        controls[selected].requestFocus()
        status.text = message(R.string.yt_loading)
        if (!started) {
            started = true
            accountWorker.execute {
                val pipe = File(filesDir, "youtube-in")
                val data = if (applicationInfo.flags and ApplicationInfo.FLAG_DEBUGGABLE != 0 && pipe.exists()) {
                    runCatching { pipe.bufferedReader().use { it.readLine() } }.getOrNull()
                } else null
                if (data != null) {
                    account(data)
                } else {
                    runOnUiThread {
                        started = false
                        busy = false
                        if (active == 1) status.text = message(R.string.yt_account)
                    }
                }
            }
        }
        submit(0, section)
    }

    private fun deliver(data: String) {
        val result = JSONObject(data)
        val action = current
        runOnUiThread {
            if (action.generation != request || active != 1 || isDestroyed) return@runOnUiThread
            busy = false
            when {
                result.optBoolean("signIn") -> status.text = message(R.string.yt_account)
                result.optBoolean("error") && action.kind == 5 -> status.text = message(R.string.yt_more_failed)
                result.optBoolean("error") -> status.text = message(if (action.kind == 0) R.string.yt_failed else R.string.yt_error)
                action.kind == 0 || action.kind == 5 -> bindVideos(result, action.generation, action.kind == 5)
                action.kind == 1 && selected == action.index + 4 -> showActions(action.index, result)
                action.kind > 1 -> status.text = message(R.string.yt_saved)
            }
        }
    }

    private fun showActions(index: Int, state: JSONObject) {
        val liked = state.getBoolean("liked")
        val disliked = state.getBoolean("disliked")
        val labels = arrayOf(message(R.string.play), message(if (liked) R.string.yt_unlike else R.string.yt_like),
            message(if (disliked) R.string.yt_undislike else R.string.yt_dislike))
        dialog = AlertDialog.Builder(this)
            .setTitle(controls[index + 4].text)
            .setItems(labels) { _, choice ->
                if (choice == 0) playVideo(index) else submit(if (choice == 1) { if (liked) 3 else 2 } else { if (disliked) 3 else 4 }, index)
            }.show()
    }

    private fun bindVideos(result: JSONObject, generation: Long, append: Boolean) {
        val videos = result.getJSONArray("videos")
        val grid = findViewById<GridLayout>(R.id.grid)
        val restore = append && controls.getOrNull(selected)?.id == R.id.more
        if (append && controls.last().id == R.id.more) {
            grid.removeView(controls.last())
            controls = controls.dropLast(1)
        }
        val offset = controls.size
        val width = (resources.displayMetrics.density * 145).toInt()
        val height = width * 9 / 16
        val buttons = List(videos.length()) { index ->
            val video = videos.getJSONObject(index)
            val button = layoutInflater.inflate(R.layout.video, grid, false) as Button
            button.text = video.getString("title")
            button.tag = video.getString("id")
            button.setOnClickListener { send(-1, index + offset) }
            val slot = android.graphics.drawable.ColorDrawable(getColor(R.color.background))
            slot.setBounds(0, 0, width, height)
            button.setCompoundDrawables(null, slot, null, null)
            grid.addView(button)
            val url = video.optString("image", "")
            if (url.isNotEmpty()) artwork.execute {
                if (generation != request) return@execute
                val bytes = thumbnail(url) ?: return@execute
                val image = BitmapFactory.decodeByteArray(bytes, 0, bytes.size) ?: return@execute
                val drawable = BitmapDrawable(resources, image)
                drawable.setBounds(0, 0, width, height)
                runOnUiThread {
                    if (generation == request) button.setCompoundDrawables(null, drawable, null, null)
                }
            }
            button
        }
        controls = controls + buttons
        if (result.getBoolean("more")) {
            val more = layoutInflater.inflate(R.layout.video, grid, false) as Button
            more.id = R.id.more
            more.text = message(R.string.yt_more)
            more.gravity = android.view.Gravity.CENTER
            more.setOnClickListener { send(-1, controls.lastIndex) }
            grid.addView(more)
            controls = controls + more
        }
        if (restore) {
            selected = offset.coerceAtMost(controls.lastIndex)
            controls[selected].isSelected = true
            controls[selected].requestFocus()
        }
        status.text = when {
            controls.size == 4 -> message(R.string.yt_empty)
            term.isNotEmpty() -> term
            section == 0 -> message(R.string.yt_collections)
            else -> message(sections[section])
        }
    }

    // screen: docs/screens/youtube-playback-controls.screen.md
    private external fun streams(requested: String): String
    private external fun transport(key: Int, position: Long, duration: Long, failed: Boolean): Long
    private val resolver = Executors.newSingleThreadExecutor()
    private var videoLayer: View? = null
    private var surface: VideoSurface? = null
    @Volatile private var playbackGeneration = 0L
    private var playbackIndex = 0
    private var playbackState = "opening"
    private var revealUntil = 0L
    private var dragging = false

    private fun playVideo(index: Int) {
        closeVideo()
        val item = controls.getOrNull(index + 4) ?: return
        val id = item.tag as? String ?: return
        val ticket = ++playbackGeneration
        playbackIndex = index
        playbackState = "opening"
        val layer = layoutInflater.inflate(R.layout.playback, null)
        videoLayer = layer
        addContentView(layer, ViewGroup.LayoutParams(-1, -1))
        layer.keepScreenOn = true
        layer.findViewById<TextView>(R.id.videoTitle).text = item.text
        layer.findViewById<Button>(R.id.toggle).apply {
            setOnClickListener { control(KeyEvent.KEYCODE_DPAD_CENTER) }
            isSelected = true
            requestFocus()
        }
        layer.findViewById<SeekBar>(R.id.timeline).setOnSeekBarChangeListener(object : SeekBar.OnSeekBarChangeListener {
            override fun onStartTrackingTouch(bar: SeekBar) { dragging = true }
            override fun onStopTrackingTouch(bar: SeekBar) {
                dragging = false
                surface?.seekTo(bar.progress.toLong())
                reveal()
            }
            override fun onProgressChanged(bar: SeekBar, progress: Int, fromUser: Boolean) {
                if (fromUser) time(layer, progress.toLong(), bar.max.toLong())
            }
        })
        layer.setOnClickListener { control(KeyEvent.KEYCODE_DPAD_CENTER) }
        reveal()
        layer.post(tick)
        resolver.execute {
            if (ticket != playbackGeneration) return@execute
            val result = try {
                JSONObject(streams(id))
            } catch (_: org.json.JSONException) {
                null
            }
            runOnUiThread {
                if (videoLayer !== layer || ticket != playbackGeneration) return@runOnUiThread
                if (result == null) {
                    playbackState = "failed"
                    reveal()
                    return@runOnUiThread
                }
                val player = VideoSurface(this, layer.findViewById(R.id.picture)) { state ->
                    if (ticket == playbackGeneration) {
                        playbackState = state
                        if (state == "ended") closeVideo() else reveal()
                    }
                }
                surface = player
                player.bindSubtitles(layer.findViewById(R.id.captions))
                player.open(result.getString("video"), if (result.isNull("audio")) null else result.getString("audio"), emptyMap(), 0L)
            }
        }
    }

    private fun closeVideo() {
        val layer = videoLayer ?: return
        playbackGeneration++
        videoLayer = null
        layer.removeCallbacks(tick)
        surface?.release()
        surface = null
        dragging = false
        (layer.parent as? ViewGroup)?.removeView(layer)
        controls.getOrNull(selected)?.requestFocus()
    }

    private fun control(key: Int) {
        val player = surface
        when (val command = transport(key, player?.positionMs ?: 0, player?.durationMs ?: 0, playbackState == "failed")) {
            -1L -> closeVideo()
            -2L -> playVideo(playbackIndex)
            -3L -> player?.toggle()
            -4L, -5L -> getSystemService(AudioManager::class.java).adjustStreamVolume(
                AudioManager.STREAM_MUSIC, if (command == -4L) AudioManager.ADJUST_RAISE else AudioManager.ADJUST_LOWER, AudioManager.FLAG_SHOW_UI)
            else -> if (command >= 0) player?.seekTo(command)
        }
        reveal()
    }

    private fun reveal() {
        revealUntil = SystemClock.uptimeMillis() + 3000
        videoLayer?.let { renderPlayback(it) }
    }

    private val tick = object : Runnable {
        override fun run() {
            val layer = videoLayer ?: return
            renderPlayback(layer)
            layer.postDelayed(this, 350)
        }
    }

    private fun time(layer: View, position: Long, duration: Long) {
        layer.findViewById<TextView>(R.id.clock).text =
            MessageFormat(getString(R.string.time_pair), resources.configuration.locales[0])
                .format(arrayOf(DateUtils.formatElapsedTime(position / 1000), DateUtils.formatElapsedTime(duration / 1000)))
    }

    private fun renderPlayback(layer: View) {
        val player = surface
        val strip = layer.findViewById<View>(R.id.strip)
        val hide = !dragging && player?.playing == true && SystemClock.uptimeMillis() > revealUntil
        strip.visibility = if (hide) View.INVISIBLE else View.VISIBLE
        if (hide) return
        val feedback = layer.findViewById<TextView>(R.id.feedback)
        val toggle = layer.findViewById<Button>(R.id.toggle)
        feedback.text = when (playbackState) {
            "opening" -> message(R.string.preparing)
            "failed" -> message(R.string.play_failed)
            "buffering" -> message(R.string.buffering)
            else -> ""
        }
        toggle.text = message(when {
            playbackState == "failed" -> R.string.retry
            player?.playing == true -> R.string.pause
            else -> R.string.play
        })
        toggle.visibility = if (playbackState == "opening") View.GONE else View.VISIBLE
        if (player == null || dragging) return
        val bar = layer.findViewById<SeekBar>(R.id.timeline)
        bar.max = player.durationMs.coerceAtMost(Int.MAX_VALUE.toLong()).toInt()
        bar.progress = player.positionMs.coerceAtMost(bar.max.toLong()).toInt()
        bar.secondaryProgress = player.bufferedMs.coerceAtMost(bar.max.toLong()).toInt()
        time(layer, player.positionMs, player.durationMs)
    }
}
