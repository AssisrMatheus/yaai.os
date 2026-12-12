package os.yaai.tv

import android.app.Activity
import android.content.ComponentName
import android.content.Intent
import android.graphics.drawable.Drawable
import android.icu.text.MessageFormat
import android.os.Bundle
import android.provider.Settings
import android.view.KeyEvent
import android.widget.Button
import android.widget.GridLayout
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
        dialog?.dismiss()
        active = 0
        request++
        discover()
        send(-3)
    }

    override fun onResume() {
        super.onResume()
        if (active == 0) discover()
    }

    override fun onDestroy() {
        request++
        worker.shutdownNow()
        actions.clear()
        actions.offer(Action(-1, 0, 0))
        accountWorker.shutdown()
        artwork.shutdownNow()
        super.onDestroy()
    }

    override fun dispatchKeyEvent(event: KeyEvent): Boolean {
        val key = event.keyCode
        if (key != KeyEvent.KEYCODE_BACK && key !in 19..23 && key != KeyEvent.KEYCODE_ENTER) {
            return super.dispatchKeyEvent(event)
        }
        if (event.action == KeyEvent.ACTION_DOWN && (event.repeatCount == 0 || key in 19..22)) send(key)
        return true
    }

    private fun send(key: Int, index: Int = -1, restored: Int = -1) {
        val result = input(selected, active, controls.size - 4, key, index, restored)
        controls.getOrNull(selected)?.isSelected = false
        selected = result.toInt()
        controls[selected].apply {
            isSelected = true
            requestFocus()
        }
        when ((result ushr 32).toInt()) {
            1 -> { active = 0; discover() }
            2 -> launch(Intent(Settings.ACTION_SETTINGS))
            3 -> launch(original?.let { Intent.makeMainActivity(it) })
            5 -> openFeed()
            4 -> if (active == 1) submit(1, selected - 4) else launch(tiles.getOrNull(selected - 4)?.let { Intent.makeMainActivity(it.component) })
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
    private data class Action(val kind: Int, val index: Int, val generation: Long)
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

    private fun submit(kind: Int, index: Int) {
        if (busy) return
        busy = true
        actions.offer(Action(kind, index, request))
    }

    private fun openFeed() {
        request++
        active = 1
        busy = false
        actions.clear()
        controls = controls.take(4)
        findViewById<GridLayout>(R.id.grid).removeAllViews()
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
        submit(0, 0)
    }

    private fun deliver(data: String) {
        val result = JSONObject(data)
        val action = current
        runOnUiThread {
            if (action.generation != request || active != 1 || isDestroyed) return@runOnUiThread
            busy = false
            when {
                result.optBoolean("signIn") -> status.text = message(R.string.yt_account)
                result.optBoolean("error") -> status.text = message(if (action.kind == 0) R.string.yt_failed else R.string.yt_error)
                action.kind == 0 -> bindVideos(result, action.generation)
                action.kind == 1 && selected == action.index + 4 -> showActions(action.index, result)
                action.kind > 1 -> status.text = message(R.string.yt_saved)
            }
        }
    }

    private fun showActions(index: Int, state: JSONObject) {
        val liked = state.getBoolean("liked")
        val disliked = state.getBoolean("disliked")
        val labels = arrayOf(message(if (liked) R.string.yt_unlike else R.string.yt_like),
            message(if (disliked) R.string.yt_undislike else R.string.yt_dislike))
        dialog = AlertDialog.Builder(this)
            .setTitle(controls[index + 4].text)
            .setItems(labels) { _, choice ->
                submit(if (choice == 0) { if (liked) 3 else 2 } else { if (disliked) 3 else 4 }, index)
            }.show()
    }

    private fun bindVideos(result: JSONObject, generation: Long) {
        val videos = result.getJSONArray("videos")
        val grid = findViewById<GridLayout>(R.id.grid)
        val width = (resources.displayMetrics.density * 145).toInt()
        val height = width * 9 / 16
        val buttons = List(videos.length()) { index ->
            val video = videos.getJSONObject(index)
            val button = layoutInflater.inflate(R.layout.video, grid, false) as Button
            button.text = video.getString("title")
            button.setOnClickListener { send(-1, index + 4) }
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
        controls = controls.take(4) + buttons
        status.text = message(if (buttons.isEmpty()) R.string.yt_empty else R.string.youtube)
    }
}
