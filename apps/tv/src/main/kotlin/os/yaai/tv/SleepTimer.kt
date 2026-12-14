package os.yaai.tv

import android.app.AlarmManager
import android.app.PendingIntent
import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent
import android.os.Handler
import android.os.Looper
import android.os.SystemClock
import android.provider.Settings
import android.widget.Toast

// screen: docs/screens/tv-settings.screen.md#device-controls
internal fun sleepDeadline(hours: Int, now: Long): Long {
    require(hours in 0..10)
    return if (hours == 0) 0L else now + hours * 3_600_000L
}

internal fun sleepDue(deadline: Long, ticket: Long, now: Long) =
    deadline > 0 && deadline == ticket && now >= deadline

// One elapsed-time deadline shared by all viewers. The broadcast survives process eviction.
internal object SleepTimer {
    const val ACTION = "com.android.internal.intent.action.REQUEST_SHUTDOWN"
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

    fun set(context: Context, hours: Int) {
        val app = context.applicationContext
        val alarms = requireNotNull(app.getSystemService(AlarmManager::class.java))
        val end = sleepDeadline(hours, SystemClock.elapsedRealtime())
        val intent = Intent(app, SleepAlarm::class.java).putExtra("end", end)
        val alarm = PendingIntent.getBroadcast(app, 0, intent, PendingIntent.FLAG_IMMUTABLE or PendingIntent.FLAG_CANCEL_CURRENT)
        wake?.let(handler::removeCallbacks)
        wake = null
        alarms.cancel(alarm)
        prefs(app).edit().clear().apply()
        if (end == 0L) return
        alarms.setAndAllowWhileIdle(AlarmManager.ELAPSED_REALTIME_WAKEUP, end, alarm)
        prefs(app).edit().putLong("end", end).putInt("hours", hours).putInt("boot", boot(app)).apply()
        resume(app)
    }

    fun resume(context: Context) {
        val app = context.applicationContext
        val end = deadline(app)
        wake?.let(handler::removeCallbacks)
        if (end == 0L) return
        val task = Runnable { expire(app, end) }
        wake = task
        handler.postDelayed(task, (end - SystemClock.elapsedRealtime()).coerceAtLeast(0L))
    }

    fun expire(context: Context, ticket: Long) {
        if (!sleepDue(deadline(context), ticket, SystemClock.elapsedRealtime())) return
        set(context, 0)
        val intent = Intent(ACTION).setPackage("android").addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)
            .putExtra("android.intent.extra.KEY_CONFIRM", false)
            .putExtra("android.intent.extra.USER_REQUESTED_SHUTDOWN", true)
        runCatching { context.startActivity(intent) }.onFailure {
            Toast.makeText(context, R.string.sleep_denied, Toast.LENGTH_LONG).show()
        }
    }
}

class SleepAlarm : BroadcastReceiver() {
    override fun onReceive(context: Context, intent: Intent) {
        SleepTimer.expire(context, intent.getLongExtra("end", 0L))
    }
}
