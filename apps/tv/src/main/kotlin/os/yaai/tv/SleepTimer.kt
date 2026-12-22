package os.yaai.tv

import android.accessibilityservice.AccessibilityService
import android.app.AlarmManager
import android.app.PendingIntent
import android.content.BroadcastReceiver
import android.content.ComponentName
import android.content.Context
import android.content.Intent
import android.content.pm.ApplicationInfo
import android.content.pm.PackageManager
import android.os.Build
import android.os.Handler
import android.os.Looper
import android.os.SystemClock
import android.provider.Settings
import android.view.accessibility.AccessibilityEvent
import android.widget.Toast
import java.util.concurrent.Executor

// screen: docs/screens/tv-settings.screen.md#device-controls
internal fun sleepDeadline(hours: Int, now: Long): Long {
    require(hours in 0..10)
    return if (hours == 0) 0L else now + hours * 3_600_000L
}

internal fun sleepDue(deadline: Long, ticket: Long, now: Long) =
    deadline > 0 && deadline == ticket && now >= deadline

// screen: docs/screens/tv-settings.screen.md#device-controls
internal fun projectorTimerSeconds(display: String, hours: Int): Int? {
    require(hours in 0..10)
    if (display != "Projector_20261201.110743") return null
    return if (hours == 0) -1 else hours * 3600
}

// MagcubicOS hands the countdown to the system while the caller is in the foreground.
internal fun requestProjectorTimer(seconds: Int, available: (ComponentName) -> Boolean,
                                  start: (Intent) -> ComponentName?): Boolean = try {
    val service = ComponentName("com.htc.closedialog", "com.htc.closedialog.TimeOffService")
    available(service) && start(Intent().setComponent(service)
        .putExtra("timeOffStatus", seconds > 0).putExtra("timeOffTime", seconds)) == service
} catch (_: PackageManager.NameNotFoundException) {
    false
} catch (_: SecurityException) {
    false
} catch (_: IllegalStateException) {
    false
}

private fun Context.timerAvailable(service: ComponentName): Boolean {
    val info = packageManager.getServiceInfo(service, 0)
    val system = ApplicationInfo.FLAG_SYSTEM or ApplicationInfo.FLAG_UPDATED_SYSTEM_APP
    return info.exported && info.enabled && info.applicationInfo.enabled &&
        info.applicationInfo.flags and system != 0 &&
        (info.permission == null || checkSelfPermission(info.permission) == PackageManager.PERMISSION_GRANTED)
}

// screen: docs/screens/tv-settings.screen.md#device-controls
// Android owns the service binding. No event or key subscriptions are needed for screen lock.
class SleepTimerService : AccessibilityService() {
    override fun onAccessibilityEvent(event: AccessibilityEvent?) = Unit
    override fun onInterrupt() = Unit

    override fun onServiceConnected() {
        connected = this
    }

    override fun onUnbind(intent: Intent): Boolean {
        if (connected === this) connected = null
        return super.onUnbind(intent)
    }

    companion object {
        private var connected: SleepTimerService? = null
        internal val ready get() = connected != null

        // The HDMI playback device sends CEC Standby during Android's normal sleep transition.
        internal fun sleep(): Boolean = try {
            connected?.performGlobalAction(GLOBAL_ACTION_LOCK_SCREEN) == true
        } catch (_: SecurityException) {
            false
        }
    }
}

// screen: docs/screens/tv-settings.screen.md#device-controls
internal enum class TimerChange { OFF, SHUTDOWN, SLEEP, NEEDS_SETUP, FAILED }

internal fun timerChange(hours: Int, display: String, connected: Boolean): TimerChange = when {
    hours == 0 -> TimerChange.OFF
    projectorTimerSeconds(display, hours) != null -> TimerChange.SHUTDOWN
    connected -> TimerChange.SLEEP
    else -> TimerChange.NEEDS_SETUP
}

// One elapsed-time deadline shared by all viewers. The broadcast survives process eviction.
internal object SleepTimer {
    private val handler = Handler(Looper.getMainLooper())
    private var wake: Runnable? = null

    private fun prefs(context: Context) = context.getSharedPreferences("sleep-timer", Context.MODE_PRIVATE)
    private fun boot(context: Context) = Settings.Global.getInt(context.contentResolver, Settings.Global.BOOT_COUNT, -1)
    private fun deadline(context: Context): Long {
        val saved = prefs(context)
        return if (saved.getInt("boot", -2) == boot(context)) saved.getLong("end", 0) else 0
    }

    fun selected(context: Context) = if (deadline(context) > SystemClock.elapsedRealtime())
        prefs(context).getInt("hours", 0) else 0

    fun label(context: Context): String {
        val remaining = deadline(context) - SystemClock.elapsedRealtime()
        if (remaining <= 0) return context.getString(R.string.setting_off)
        val minutes = (remaining + 59_999L) / 60_000L
        return String.format(context.resources.configuration.locales[0], "%d:%02d", minutes / 60, minutes % 60)
    }

    fun set(context: Context, hours: Int, worker: Executor, done: (TimerChange) -> Unit) {
        val app = context.applicationContext
        val change = timerChange(hours, Build.DISPLAY, SleepTimerService.ready)
        val seconds = projectorTimerSeconds(Build.DISPLAY, hours)
        if (seconds == null) {
            if (change != TimerChange.NEEDS_SETUP) replace(app, hours, projector = false)
            done(change)
            return
        }
        worker.execute {
            val accepted = requestProjectorTimer(seconds, app::timerAvailable, app::startService)
            handler.post {
                if (accepted) replace(app, hours, projector = true)
                done(if (accepted) change else TimerChange.FAILED)
            }
        }
    }

    private fun replace(app: Context, hours: Int, projector: Boolean) {
        val alarms = requireNotNull(app.getSystemService(AlarmManager::class.java))
        val end = sleepDeadline(hours, SystemClock.elapsedRealtime())
        val intent = Intent(app, SleepAlarm::class.java).putExtra("end", end)
        val alarm = PendingIntent.getBroadcast(app, 0, intent, PendingIntent.FLAG_IMMUTABLE or PendingIntent.FLAG_CANCEL_CURRENT)
        wake?.let(handler::removeCallbacks)
        wake = null
        alarms.cancel(alarm)
        prefs(app).edit().clear().apply()
        if (end == 0L) return
        // Keep the deadline for the label only when the projector owns expiry.
        if (!projector) alarms.setAndAllowWhileIdle(AlarmManager.ELAPSED_REALTIME_WAKEUP, end, alarm)
        prefs(app).edit().putLong("end", end).putInt("hours", hours).putInt("boot", boot(app))
            .putBoolean("projector", projector).apply()
        resume(app)
    }

    private fun localDeadline(context: Context) =
        if (prefs(context).getBoolean("projector", false)) 0L else deadline(context)

    fun resume(context: Context) {
        val app = context.applicationContext
        val end = localDeadline(app)
        wake?.let(handler::removeCallbacks)
        if (end == 0L) return
        val task = Runnable { expire(app, end) }
        wake = task
        handler.postDelayed(task, (end - SystemClock.elapsedRealtime()).coerceAtLeast(0L))
    }

    fun expire(context: Context, ticket: Long) {
        if (!sleepDue(localDeadline(context), ticket, SystemClock.elapsedRealtime())) return
        replace(context.applicationContext, 0, projector = false)
        if (!SleepTimerService.sleep()) {
            Toast.makeText(context, R.string.sleep_denied, Toast.LENGTH_LONG).show()
        }
    }
}

class SleepAlarm : BroadcastReceiver() {
    override fun onReceive(context: Context, intent: Intent) {
        SleepTimer.expire(context, intent.getLongExtra("end", 0L))
    }
}
