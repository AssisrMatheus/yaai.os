package os.yaai.tv

import android.app.Activity
import android.app.role.RoleManager
import android.content.ComponentName
import android.content.Context
import android.content.Intent
import android.content.pm.ApplicationInfo
import android.content.pm.PackageManager
import android.media.tv.TvContract
import android.media.tv.TvInputInfo
import android.media.tv.TvInputManager
import android.media.tv.TvView
import android.os.Build
import android.os.Bundle
import android.provider.Settings
import android.widget.Toast

// screen: docs/screens/tv-settings.screen.md#projector-and-inputs
internal data class ProjectionTool(val label: Int, val intent: Intent, val input: String? = null,
                                   val name: String? = null) {
    val isInput get() = input != null || label == R.string.hdmi_input || label == R.string.input_source
}

internal fun firmwareTools(available: (ComponentName) -> Boolean): List<ProjectionTool> = buildList {
    fun tool(label: Int, vararg candidates: String) {
        val component = candidates.mapNotNull(ComponentName::unflattenFromString).firstOrNull(available) ?: return
        add(ProjectionTool(label, Intent().setComponent(component)))
    }
    tool(R.string.hdmi_input, "com.softwinner.awlivetv/.MainActivity")
    tool(R.string.input_source, "com.softwinner.awsource/.MainActivity")
    tool(R.string.projection, "com.htc.luminaos/.activity.MainSettingActivity",
        "com.htc.magcubicos/.activity.settings.MainSettingActivity", "com.htc.htcsettings/com.htc.activity.HomeActivity")
    tool(R.string.projection_mode, "com.htc.magcubicos/.activity.settings.ProjectActivity",
        "com.htc.luminaos/.activity.settings.ProjectActivity")
    tool(R.string.keystone, "com.htc.luminaos/.activity.settings.CorrectionActivity",
        "com.htc.magcubicos/.activity.settings.CorrectionActivity")
}

// screen: docs/screens/tv-settings.screen.md#projector-and-inputs
internal fun supportsOneTouch(tools: List<ProjectionTool>, display: String, camera: () -> String?): Boolean =
    display == "Projector_20261201.110743" && tools.any {
        it.intent.component?.flattenToShortString() == "com.htc.magcubicos/.activity.settings.MainSettingActivity"
    } && camera() == "1"

// Only the firmware consumes and clears this trigger. Never toggle it off during calibration.
internal fun requestOneTouch(pending: String?, running: String?, submit: () -> Boolean): Boolean =
    pending == "0" && running == "0" && submit()

// Android vendor utilities run as the launcher, with no shell or elevated permissions.
private fun firmwareCommand(vararg args: String): String? = runCatching {
    val process = ProcessBuilder(*args).redirectErrorStream(true).start()
    try {
        if (process.waitFor(1, java.util.concurrent.TimeUnit.SECONDS) && process.exitValue() == 0)
            process.inputStream.bufferedReader().use { it.readLine().orEmpty() }
        else null
    } finally {
        if (process.isAlive) process.destroyForcibly()
        process.inputStream.close()
        process.outputStream.close()
    }
}.getOrNull()

internal fun List<ProjectionTool>.hasOneTouch() = supportsOneTouch(this, Build.DISPLAY) {
    firmwareCommand("/system/bin/getprop", "persist.sys.camok")
}

internal fun startOneTouch(stillRequested: () -> Boolean): Boolean = requestOneTouch(
    firmwareCommand("/system/bin/getprop", "hotack.sensor.anti_shake"),
    firmwareCommand("/system/bin/getprop", "hotack.vaf.runEnable")
) {
    stillRequested() && firmwareCommand("/system/bin/setprop", "hotack.sensor.anti_shake", "1") != null
}

internal fun Context.firmwareActivity(component: ComponentName): Boolean = runCatching {
    val info = packageManager.getActivityInfo(component, 0)
    val system = ApplicationInfo.FLAG_SYSTEM or ApplicationInfo.FLAG_UPDATED_SYSTEM_APP
    info.exported && info.enabled && info.applicationInfo.enabled &&
        info.applicationInfo.flags and system != 0 &&
        (info.permission == null || checkSelfPermission(info.permission) == PackageManager.PERMISSION_GRANTED)
}.getOrDefault(false)

private const val EXTRA_PORT = "os.yaai.tv.HDMI_PORT"

private fun Context.hdmiInputs(): List<ProjectionTool> {
    val manager = getSystemService(TvInputManager::class.java) ?: return emptyList()
    return manager.tvInputList.mapNotNull { port ->
        runCatching {
            if (port.type != TvInputInfo.TYPE_HDMI || !port.isPassthroughInput ||
                manager.getInputState(port.id) != TvInputManager.INPUT_STATE_CONNECTED) return@mapNotNull null
            val uri = TvContract.buildChannelUriForPassthroughInput(port.id)
            val intent = Intent(Intent.ACTION_VIEW, uri)
            val handler = packageManager.queryIntentActivities(intent, PackageManager.MATCH_DEFAULT_ONLY)
                .map { ComponentName(it.activityInfo.packageName, it.activityInfo.name) }
                .firstOrNull { firmwareActivity(it) }
            val route = if (handler != null) intent.setComponent(handler)
                else Intent(this, HdmiActivity::class.java).putExtra(EXTRA_PORT, port.id)
            val label = port.loadCustomLabel(this) ?: port.loadLabel(this)
            ProjectionTool(R.string.hdmi_input, route, port.id, label?.toString())
        }.getOrNull()
    }
}

// Query binder services on the worker. Never start an activity during discovery.
internal fun Context.projectionTools(): List<ProjectionTool> {
    val ports = runCatching { hdmiInputs() }.getOrDefault(emptyList())
    val tools = firmwareTools(::firmwareActivity)
    return ports + tools
}

// screen: docs/screens/tv-settings.screen.md#projector-and-inputs
internal fun settingsRoots(available: (ComponentName) -> Boolean): List<ComponentName> =
    listOf(ComponentName("com.android.tv.settings", "com.android.tv.settings.MainSettings"),
        ComponentName("com.android.settings", "com.android.settings.Settings")).filter(available)

internal fun openDestination(intent: Intent, available: (ComponentName) -> Boolean,
                             direct: Boolean = false, launch: (Intent) -> Unit): Boolean {
    fun start(target: Intent) = runCatching { launch(target) }.isSuccess
    if (intent.action != Settings.ACTION_SETTINGS) return start(intent)
    if (!direct && start(intent)) return true
    return settingsRoots(available).any { start(Intent().setComponent(it)) } || (direct && start(intent))
}

internal fun Activity.openSystem(intent: Intent) {
    val direct = intent.action == Settings.ACTION_SETTINGS && intent.resolveActivity(packageManager) == null
    if (!openDestination(intent, ::firmwareActivity, direct, ::startActivity))
        Toast.makeText(this, R.string.unavailable, Toast.LENGTH_SHORT).show()
}

private const val REQUEST_HOME_ROLE = 101

internal fun Activity.chooseHome() {
    val request = runCatching {
        val roles = getSystemService(RoleManager::class.java)
        if (roles != null && roles.isRoleAvailable(RoleManager.ROLE_HOME) && !roles.isRoleHeld(RoleManager.ROLE_HOME))
            roles.createRequestRoleIntent(RoleManager.ROLE_HOME) else null
    }.getOrNull()
    // The permission controller uses the calling package supplied by startActivityForResult.
    if (request == null || runCatching { startActivityForResult(request, REQUEST_HOME_ROLE) }.isFailure) {
        openSystem(Intent(Settings.ACTION_HOME_SETTINGS))
    }
}

// screen: docs/screens/tv-settings.screen.md#projector-and-inputs
/** The platform owns the video surface and audio path. Only connected passthrough IDs enter here. */
class HdmiActivity : Activity() {
    private lateinit var surface: TvView
    private val expired = Runnable { unavailable() }

    override fun onCreate(state: Bundle?) {
        super.onCreate(state)
        surface = TvView(this).apply { keepScreenOn = true }
        setContentView(surface)
        window.insetsController?.hide(android.view.WindowInsets.Type.systemBars())
    }

    override fun onStart() {
        super.onStart()
        val port = intent.getStringExtra(EXTRA_PORT) ?: return unavailable()
        surface.setCallback(object : TvView.TvInputCallback() {
            override fun onConnectionFailed(inputId: String) = unavailable()
            override fun onDisconnected(inputId: String) = unavailable()
            override fun onVideoAvailable(inputId: String) { surface.removeCallbacks(expired) }
            override fun onVideoUnavailable(inputId: String, reason: Int) { awaitSignal() }
        })
        awaitSignal()
        runCatching { surface.tune(port, TvContract.buildChannelUriForPassthroughInput(port)) }
            .onFailure { unavailable() }
    }

    private fun awaitSignal() {
        surface.removeCallbacks(expired)
        surface.postDelayed(expired, SIGNAL_TIMEOUT_MS)
    }

    private fun unavailable() {
        if (isFinishing || isDestroyed) return
        Toast.makeText(this, R.string.unavailable, Toast.LENGTH_SHORT).show()
        finish()
    }

    override fun onStop() {
        surface.removeCallbacks(expired)
        surface.setCallback(null)
        surface.reset()
        super.onStop()
    }

    companion object {
        private const val SIGNAL_TIMEOUT_MS = 10000L
    }
}
