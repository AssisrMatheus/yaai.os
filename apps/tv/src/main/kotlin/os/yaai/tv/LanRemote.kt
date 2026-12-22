package os.yaai.tv

import android.app.Activity
import android.app.AlertDialog
import android.content.Intent
import android.net.ConnectivityManager
import android.net.LinkAddress
import android.net.NetworkCapabilities
import android.os.Build
import android.os.Handler
import android.os.Looper
import android.view.KeyEvent
import android.view.WindowManager
import android.widget.Toast
import java.net.Inet4Address
import java.security.SecureRandom
import java.util.concurrent.Executors

// screen: docs/screens/tv-settings.screen.md#device-controls
internal class LanRemote(private val host: Activity) {
    private val worker = Executors.newSingleThreadExecutor()
    private val main = Handler(Looper.getMainLooper())
    @Volatile private var generation = 0L
    private var key: String? = null
    private var details: AlertDialog? = null
    private var route: LinkAddress? = null
    private var ready = false
    private var nextCheck = 0L
    var onChange: (() -> Unit)? = null
    var enabled = false
        private set

    private external fun listen(address: String, prefix: Int, secret: String, ticket: Long, status: String)

    // Snapshot at bind time. Never start a system screen during discovery.
    private fun capabilities(): String {
        val manager = host.packageManager
        val report = org.json.JSONObject().put("android", Build.VERSION.RELEASE)
            .put("sdk", Build.VERSION.SDK_INT).put("model", Build.MODEL)
            .put("display", Build.DISPLAY).put("board", Build.BOARD).put("hardware", Build.HARDWARE)
        if (Build.VERSION.SDK_INT >= 31) report.put("soc", Build.SOC_MODEL)
        val roots = settingsRoots(host::firmwareActivity)
        val controls = firmwareTools(host::firmwareActivity).mapNotNull { it.intent.component }
        report.put("settingsRoots", org.json.JSONArray(roots.map { it.flattenToShortString() }))
        report.put("projectorControls", org.json.JSONArray(controls.map { it.flattenToShortString() }))
        for (pkg in listOf("com.android.settings", "com.android.tv.settings", "com.htc.magcubicos",
                "com.htc.luminaos", "com.htc.htcsettings", "com.softwinner.awlivetv",
                "com.softwinner.awsource", "com.hysd.vafocus")) {
            val state = runCatching {
                val info = manager.getApplicationInfo(pkg, android.content.pm.PackageManager.MATCH_DISABLED_COMPONENTS)
                if (info.enabled) "enabled" else "disabled"
            }.getOrDefault("not visible")
            report.put(pkg, state)
        }
        for (action in listOf(android.provider.Settings.ACTION_SETTINGS, android.provider.Settings.ACTION_WIFI_SETTINGS,
                android.provider.Settings.ACTION_APPLICATION_DEVELOPMENT_SETTINGS,
                "com.android.internal.intent.action.REQUEST_SHUTDOWN")) {
            val info = manager.resolveActivity(Intent(action), android.content.pm.PackageManager.MATCH_DEFAULT_ONLY)?.activityInfo
            val permitted = info != null && info.exported && (info.permission == null ||
                host.checkSelfPermission(info.permission) == android.content.pm.PackageManager.PERMISSION_GRANTED)
            report.put(action, org.json.JSONObject().put("package", info?.packageName ?: "unavailable")
                .put("permitted", permitted))
        }
        return report.toString()
    }

    fun toggle() {
        if (enabled) {
            enabled = false
            pause()
            key = null
            onChange?.invoke()
        } else {
            enabled = true
            start()
        }
    }

    fun resume() {
        if (enabled) start()
    }

    private fun start() {
        val ticket = ++generation
        val saved = key
        worker.execute {
            if (ticket != generation) return@execute
            ready = false
            val secret = saved ?: ByteArray(16).also { SecureRandom().nextBytes(it) }
                .joinToString("") { "%02x".format(it) }
            route = host.privateNetwork()
            val link = route
            if (link != null) {
                onReady = {
                    key = secret
                    if (saved == null) {
                        onChange?.invoke()
                        showKey(link, secret)
                    }
                }
                listen(link.address.hostAddress ?: "", link.prefixLength, secret, ticket, capabilities())
                onReady = null
            }
            main.post {
                if (ticket == generation) {
                    enabled = false
                    key = null
                    details?.dismiss()
                    onChange?.invoke()
                    Toast.makeText(host, R.string.lan_failed, Toast.LENGTH_LONG).show()
                }
            }
        }
    }

    private fun showKey(link: LinkAddress, secret: String) {
        details = AlertDialog.Builder(host).setTitle(R.string.lan_remote)
            .setMessage("${link.address.hostAddress}:8765\n\n${host.getString(R.string.lan_key)}\n$secret")
            .setPositiveButton(android.R.string.ok, null).create().also {
                it.window?.addFlags(WindowManager.LayoutParams.FLAG_SECURE)
                it.show()
            }
    }

    // Called on the socket worker after bind and before accepting the next peer.
    private var onReady: (() -> Unit)? = null
    private fun current(ticket: Long): Boolean {
        if (ticket != generation) return false
        val now = android.os.SystemClock.elapsedRealtime()
        if (!ready || now >= nextCheck) {
            if (route != host.privateNetwork()) return false
            nextCheck = now + 1000
        }
        if (!ready) {
            ready = true
            val notify = onReady
            main.post { if (ticket == generation) notify?.invoke() }
        }
        return true
    }

    private fun dispatch(ticket: Long, command: String) {
        if (ticket != generation || host.privateNetwork() != route) return
        val launch = if (command.startsWith("launch ")) {
            val name = command.substringAfter(' ')
            host.packageManager.getLeanbackLaunchIntentForPackage(name)
                ?: host.packageManager.getLaunchIntentForPackage(name)
        } else null
        main.post {
            if (ticket != generation || !host.hasWindowFocus()) return@post
            when {
                command.startsWith("android.settings.") -> host.openSystem(Intent(command))
                command == "install" -> chooseApk()
                launch != null -> host.openSystem(launch)
                else -> {
                    val keyCode = when (command) {
                        "up" -> KeyEvent.KEYCODE_DPAD_UP
                        "down" -> KeyEvent.KEYCODE_DPAD_DOWN
                        "left" -> KeyEvent.KEYCODE_DPAD_LEFT
                        "right" -> KeyEvent.KEYCODE_DPAD_RIGHT
                        "ok" -> KeyEvent.KEYCODE_DPAD_CENTER
                        "back" -> KeyEvent.KEYCODE_BACK
                        "playpause" -> KeyEvent.KEYCODE_MEDIA_PLAY_PAUSE
                        "menu" -> KeyEvent.KEYCODE_MENU
                        else -> {
                            Toast.makeText(host, R.string.unavailable, Toast.LENGTH_SHORT).show()
                            return@post
                        }
                    }
                    host.dispatchKeyEvent(KeyEvent(KeyEvent.ACTION_DOWN, keyCode))
                    host.dispatchKeyEvent(KeyEvent(KeyEvent.ACTION_UP, keyCode))
                }
            }
        }
    }

    private fun chooseApk() {
        val picker = Intent(Intent.ACTION_OPEN_DOCUMENT).addCategory(Intent.CATEGORY_OPENABLE)
            .setType(APK)
        runCatching { host.startActivityForResult(picker, PICK_APK) }.onFailure {
            Toast.makeText(host, R.string.unavailable, Toast.LENGTH_SHORT).show()
        }
    }

    fun install(data: Intent?) {
        val uri = data?.data ?: return
        if (!enabled || uri.scheme != "content") return
        host.openSystem(Intent(Intent.ACTION_VIEW).setDataAndType(uri, APK)
            .addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION))
    }

    fun pause() {
        if (enabled && key == null) {
            enabled = false
            onChange?.invoke()
        }
        generation++
        details?.dismiss()
        details = null
    }

    fun close() {
        pause()
        worker.shutdownNow()
    }

    companion object {
        const val PICK_APK = 102
        private const val APK = "application/vnd.android.package-archive"
    }
}

// screen: docs/screens/tv-settings.screen.md#device-controls
internal fun Activity.privateNetwork(): LinkAddress? {
    val manager = getSystemService(ConnectivityManager::class.java) ?: return null
    val active = manager.activeNetwork ?: return null
    val caps = manager.getNetworkCapabilities(active) ?: return null
    if (!caps.hasCapability(NetworkCapabilities.NET_CAPABILITY_NOT_VPN) ||
        !(caps.hasTransport(NetworkCapabilities.TRANSPORT_WIFI) ||
            caps.hasTransport(NetworkCapabilities.TRANSPORT_ETHERNET))) return null
    return manager.getLinkProperties(active)?.linkAddresses?.firstOrNull {
        it.address is Inet4Address && it.address.isSiteLocalAddress && it.prefixLength in 8..30
    }
}
