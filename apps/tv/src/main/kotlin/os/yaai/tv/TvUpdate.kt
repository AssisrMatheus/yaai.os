package os.yaai.tv

import android.app.Activity
import android.content.Intent
import android.content.pm.PackageManager
import android.os.SystemClock
import android.view.KeyEvent
import android.view.View
import android.widget.Button
import android.widget.Toast
import androidx.core.content.FileProvider
import java.io.File
import java.util.concurrent.Executors

// screen: docs/screens/tv-home.screen.md#view
// The optional action is outside the fixed Rust destinations and never offsets a card index.
internal class TvUpdate(private val host: Activity) {
    private val button = host.findViewById<Button>(R.id.tv_update)
    private val settings = host.findViewById<Button>(R.id.settings)
    private val worker = Executors.newSingleThreadExecutor()
    private var checking = false
    private var downloading = false
    private val refresh = Runnable { check() }
    private var nextCheck = 0L
    private external fun release(token: String, installed: Int, path: String): Int

    init {
        button.setOnClickListener {
            if (downloading) return@setOnClickListener
            host.findViewById<NavigationBar>(R.id.navigation).dismissTip()
            downloading = true
            button.contentDescription = host.getString(R.string.update_downloading)
            Toast.makeText(host, R.string.update_downloading, Toast.LENGTH_LONG).show()
            worker.execute {
                val apk = runCatching { download() }.getOrNull()
                host.runOnUiThread {
                    if (host.isDestroyed) return@runOnUiThread
                    downloading = false
                    button.contentDescription = host.getString(R.string.tv_update)
                    if (apk == null || !host.hasWindowFocus() || !install(apk)) {
                        Toast.makeText(host, R.string.update_failed, Toast.LENGTH_LONG).show()
                    }
                }
            }
        }
    }

    fun key(event: KeyEvent): Boolean {
        if (!button.isShown) return false
        if (button.hasFocus()) {
            if (event.action == KeyEvent.ACTION_DOWN && event.repeatCount == 0) {
                when (event.keyCode) {
                    KeyEvent.KEYCODE_DPAD_LEFT, KeyEvent.KEYCODE_BACK -> {
                        settings.isSelected = true
                        settings.requestFocus()
                    }
                    KeyEvent.KEYCODE_DPAD_CENTER, KeyEvent.KEYCODE_ENTER -> button.performClick()
                    KeyEvent.KEYCODE_DPAD_RIGHT, KeyEvent.KEYCODE_DPAD_UP, KeyEvent.KEYCODE_DPAD_DOWN -> Unit
                    else -> return false
                }
            }
            return event.keyCode in 19..23 || event.keyCode == KeyEvent.KEYCODE_BACK || event.keyCode == KeyEvent.KEYCODE_ENTER
        }
        if (!settings.hasFocus() || event.keyCode != KeyEvent.KEYCODE_DPAD_RIGHT) return false
        if (event.action == KeyEvent.ACTION_DOWN) {
            settings.isSelected = false
            button.requestFocus()
        }
        return true
    }

    fun check() {
        button.removeCallbacks(refresh)
        val now = SystemClock.elapsedRealtime()
        if (!checking && !downloading && now >= nextCheck) {
            nextCheck = now + 60 * 60 * 1000
            checking = true
            worker.execute {
                val available = runCatching { fetch("") > 0 }.getOrDefault(false)
                host.runOnUiThread {
                    checking = false
                    if (host.isDestroyed || downloading) return@runOnUiThread
                    if (!available && button.hasFocus()) {
                        settings.isSelected = true
                        settings.requestFocus()
                    }
                    button.visibility = if (available) View.VISIBLE else View.GONE
                }
            }
        }
        button.postDelayed(refresh, (nextCheck - now).coerceAtLeast(60_000))
    }

    private fun fetch(path: String): Int {
        val file = host.noBackupFilesDir.resolve("release-token")
        if (file.length() !in 1L..512L) return 0
        val token = file.readText().trim()
        if (token.isBlank()) return 0
        val current = host.packageManager.getPackageInfo(host.packageName, 0)
        return release(token, current.longVersionCode.toInt(), path)
    }

    private fun download(): File? {
        val folder = host.cacheDir.resolve("updates")
        folder.mkdirs()
        val apk = File.createTempFile("update", ".apk", folder)
        try {
            val version = fetch(apk.path)
            if (version <= 0) return null
            val manager = host.packageManager
            val flags = PackageManager.GET_SIGNING_CERTIFICATES
            val current = manager.getPackageInfo(host.packageName, flags)
            val update = manager.getPackageArchiveInfo(apk.path, flags) ?: return null
            val signer = current.signingInfo?.apkContentsSigners?.singleOrNull() ?: return null
            if (update.packageName != host.packageName || update.longVersionCode != version.toLong() ||
                update.longVersionCode <= current.longVersionCode ||
                update.signingInfo?.apkContentsSigners?.singleOrNull() != signer) return null
            val verified = folder.resolve("yaai-tv.apk")
            return verified.takeIf { apk.renameTo(it) }
        } finally {
            apk.delete()
        }
    }

    private fun install(apk: File) = runCatching {
        val uri = FileProvider.getUriForFile(host, "os.yaai.tv.updates", apk)
        host.startActivity(Intent(Intent.ACTION_VIEW).apply {
            setDataAndType(uri, "application/vnd.android.package-archive")
            addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION)
        })
    }.isSuccess

    fun close() {
        button.removeCallbacks(refresh)
        worker.shutdownNow()
    }
}
