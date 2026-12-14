package os.yaai.tv

import android.app.Activity
import android.app.AlertDialog
import android.app.Dialog
import android.content.Intent
import android.content.pm.PackageManager
import android.os.SystemClock
import android.net.LinkAddress
import java.security.SecureRandom
import android.view.KeyEvent
import android.view.View
import android.widget.Button
import android.widget.Toast
import androidx.core.content.FileProvider
import java.io.File
import java.util.concurrent.Executors

// screen: docs/screens/tv-settings.screen.md#behaviours
internal enum class UpdateResult { ACCESS, FAILED, CURRENT, AVAILABLE }

internal fun updateResult(code: Int, installed: Long) = when {
    code < 0 -> UpdateResult.ACCESS
    code == 0 -> UpdateResult.FAILED
    code > installed -> UpdateResult.AVAILABLE
    else -> UpdateResult.CURRENT
}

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

    private val tokenFile get() = host.noBackupFilesDir.resolve("release-token")
    private val installed get() = host.packageManager.getPackageInfo(host.packageName, 0)
    private var dialog: Dialog? = null

    private fun saved(): String? = tokenFile.takeIf { it.length() in 1L..512L }
        ?.readText()?.trim()?.takeIf { it.isNotBlank() }

    private fun fetch(path: String): Int {
        val token = saved() ?: return 0
        return release(token, installed.longVersionCode.toInt(), path)
    }

    @Volatile private var generation = 0L
    private var route: LinkAddress? = null
    @Volatile private var onReady: (() -> Unit)? = null
    private val listener = Executors.newSingleThreadExecutor()
    private external fun phone(address: String, prefix: Int, key: ByteArray, html: String, script: String, ticket: Long): String

    fun dismiss() {
        generation++
        onReady = null
        dialog?.dismiss()
        dialog = null
    }

    private fun show(next: Dialog) {
        dialog = next
        next.setOnDismissListener { if (dialog === next) dialog = null }
        next.show()
    }

    // JNI calls this only on the listener thread after binding the private address.
    private fun active(ticket: Long): Boolean {
        if (ticket != generation || route != host.privateNetwork()) return false
        if (onReady != null) host.runOnUiThread {
            if (ticket == generation) {
                onReady?.invoke()
                onReady = null
            }
        }
        return ticket == generation
    }

    private fun page(): String {
        val labels = mapOf("title" to R.string.update_access, "source" to R.string.update_source,
            "token" to R.string.update_token, "send" to R.string.update_verify, "sent" to R.string.update_sent,
            "expired" to R.string.update_expired, "instructions" to R.string.update_instructions)
        val template = host.assets.open("phone.html").bufferedReader().use { it.readText() }
        return labels.entries.fold(template.replace("{{lang}}", host.resources.configuration.locales[0].toLanguageTag())) {
            html, (key, label) -> html.replace("{{$key}}", android.text.TextUtils.htmlEncode(host.getString(label)))
        }
    }

    private fun setup(denied: Boolean) {
        dismiss()
        val ticket = generation
        val link = host.privateNetwork()
        val address = link?.address?.hostAddress
        if (address == null) return unavailable()
        route = link
        val opening = AlertDialog.Builder(host).setMessage(R.string.update_checking)
            .setNegativeButton(R.string.cancel) { _, _ -> dismiss() }.setOnCancelListener { dismiss() }.create()
        show(opening)
        val key = ByteArray(32).also { SecureRandom().nextBytes(it) }
        val offer = PairingOffer.updates("$address:8766", key.joinToString("") { "%02x".format(it) })
        onReady = {
            opening.dismiss()
            val pairing = ServicePairing(host, offer, worker) { dismiss() }
            pairing.setupUpdates(denied)
            show(pairing)
        }
        listener.execute {
            val token = runCatching {
                val script = host.assets.open("phone.js").bufferedReader().use { it.readText() }
                phone(address, link.prefixLength, key, page(), script, ticket)
            }.getOrNull()
            key.fill(0)
            host.runOnUiThread {
                if (ticket != generation || host.isDestroyed) return@runOnUiThread
                dismiss()
                if (token.isNullOrBlank()) unavailable() else manual(token)
            }
        }
    }

    private fun unavailable() = show(AlertDialog.Builder(host).setMessage(R.string.update_lan)
        .setNegativeButton(R.string.cancel, null).setPositiveButton(R.string.retry) { _, _ -> setup(false) }.create())

    // screen: docs/screens/tv-settings.screen.md#behaviours
    fun manual(replacement: String? = null) {
        dismiss()
        if (downloading) {
            Toast.makeText(host, R.string.update_downloading, Toast.LENGTH_LONG).show()
            return
        }
        val current = installed
        val progress = AlertDialog.Builder(host).setTitle(R.string.check_updates)
            .setMessage(R.string.update_checking).setNegativeButton(R.string.cancel, null).create()
        show(progress)
        worker.execute {
            var missing = false
            val code = runCatching {
                val token = replacement ?: saved()
                missing = token == null
                if (token == null) -1 else release(token, 0, "")
            }.getOrDefault(0)
            val result = updateResult(code, current.longVersionCode)
            val saving = code > 0 && replacement != null
            val pending = if (saving) stage(requireNotNull(replacement)) else null
            host.runOnUiThread {
                try {
                    if (host.isDestroyed || dialog !== progress || !progress.isShowing) return@runOnUiThread
                    dismiss()
                    if (result == UpdateResult.ACCESS) {
                        if (replacement == null) button.visibility = View.GONE
                        setup(!missing)
                    } else if (saving && pending?.renameTo(tokenFile) != true) {
                        Toast.makeText(host, R.string.update_failed, Toast.LENGTH_LONG).show()
                    } else {
                        status(result, current.versionName.orEmpty(), replacement)
                    }
                } finally {
                    if (pending != null) pending.delete()
                }
            }
        }
    }

    private fun status(result: UpdateResult, version: String, replacement: String?) {
        if (result != UpdateResult.FAILED) {
            button.visibility = if (result == UpdateResult.AVAILABLE) View.VISIBLE else View.GONE
        }
        val message = when (result) {
            UpdateResult.CURRENT -> R.string.update_current
            UpdateResult.AVAILABLE -> R.string.update_available
            else -> R.string.update_network
        }
        val status = AlertDialog.Builder(host).setTitle(R.string.check_updates)
            .setMessage(host.getString(R.string.update_version, version) + "\n\n" + host.getString(message))
            .setNeutralButton(R.string.update_access) { _, _ -> setup(false) }
            .setNegativeButton(android.R.string.cancel, null)
        if (result == UpdateResult.AVAILABLE) status.setPositiveButton(R.string.tv_update) { _, _ -> button.performClick() }
        if (result == UpdateResult.FAILED) status.setPositiveButton(R.string.retry) { _, _ -> manual(replacement) }
        show(status.create())
    }

    // Write off the main thread. Commit only after the active dialog is checked.
    private fun stage(token: String): File? = runCatching {
        val pending = File.createTempFile("release", ".tmp", host.noBackupFilesDir)
        runCatching { pending.writeText(token) }.onFailure { pending.delete() }.getOrThrow()
        pending
    }.getOrNull()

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
        dismiss()
        button.removeCallbacks(refresh)
        listener.shutdownNow()
        worker.shutdownNow()
    }
}
