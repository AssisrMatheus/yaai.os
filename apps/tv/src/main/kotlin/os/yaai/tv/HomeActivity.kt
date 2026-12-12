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

// Native surface and lifecycle bridge. Rust owns the selection and command decisions.
// screen: docs/screens/tv-home.screen.md
class HomeActivity : Activity() {
    private external fun input(current: Int, count: Int, key: Int, index: Int, restored: Int): Long

    private data class Tile(val component: ComponentName, val label: String, val icon: Drawable)
    private val worker = Executors.newSingleThreadExecutor()
    private var request = 0L
    private var tiles = emptyList<Tile>()
    private var original: ComponentName? = null
    private lateinit var controls: List<Button>
    private lateinit var status: TextView
    private var selected = 0

    override fun onCreate(state: Bundle?) {
        super.onCreate(state)
        System.loadLibrary("yaai_tv")
        setContentView(R.layout.home)
        controls = listOf(R.id.apps, R.id.settings, R.id.original).map { findViewById<Button>(it) }
        controls.forEachIndexed { index, button ->
            button.setOnClickListener { send(-1, index) }
        }
        status = findViewById(R.id.status)
        send(-3)
    }

    override fun onNewIntent(intent: Intent) {
        super.onNewIntent(intent)
        send(-3)
    }

    override fun onResume() {
        super.onResume()
        discover()
    }

    override fun onDestroy() {
        request++
        worker.shutdownNow()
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
        val result = input(selected, tiles.size, key, index, restored)
        controls.getOrNull(selected)?.isSelected = false
        selected = result.toInt()
        controls[selected].apply {
            isSelected = true
            requestFocus()
        }
        when ((result ushr 32).toInt()) {
            1 -> discover()
            2 -> launch(Intent(Settings.ACTION_SETTINGS))
            3 -> launch(original?.let { Intent.makeMainActivity(it) })
            4 -> launch(tiles.getOrNull(selected - 3)?.let { Intent.makeMainActivity(it.component) })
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
        val old = tiles.getOrNull(selected - 3)?.component?.packageName
        val restored = entries.indexOfFirst { it.component.packageName == old }
        val grid = findViewById<GridLayout>(R.id.grid)
        grid.removeAllViews()
        val buttons = entries.mapIndexed { index, entry ->
            val button = layoutInflater.inflate(R.layout.tile, grid, false) as Button
            val size = (resources.displayMetrics.density * 56).toInt()
            entry.icon.setBounds(0, 0, size, size)
            button.setCompoundDrawables(null, entry.icon, null, null)
            button.text = entry.label
            button.setOnClickListener { send(-1, index + 3) }
            grid.addView(button)
            button
        }
        controls = controls.take(3) + buttons
        status.text = message(if (entries.isEmpty()) R.string.empty else R.string.installed)
        send(-2, entries.size, restored)
        tiles = entries
    }
}
