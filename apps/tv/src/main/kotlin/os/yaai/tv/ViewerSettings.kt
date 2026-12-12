package os.yaai.tv

import android.app.Activity
import android.app.AlertDialog
import android.icu.text.MessageFormat
import android.icu.text.NumberFormat
import org.json.JSONObject

// screen: docs/screens/tv-home.screen.md#preferences
internal class ViewerSettings(
    private val host: Activity,
    private val device: () -> Unit,
    private val save: (JSONObject, (Boolean) -> Unit) -> Unit
) {
    private var sheet: AlertDialog? = null
    private var generation = 0L

    fun close() {
        generation++
        sheet?.dismiss()
        sheet = null
    }

    private class Option(val key: String, val title: Int, val values: List<Any>, val labels: List<String>)

    fun show(viewer: String, prefs: JSONObject?, focus: Int = 0) {
        close()
        val ticket = generation
        val locale = host.resources.configuration.locales[0]
        val scale = NumberFormat.getPercentInstance(locale)
        val speed = MessageFormat(host.getString(R.string.rate_label), locale)
        fun numbers(key: String, title: Int, values: List<Int>, label: (Int) -> String) =
            Option(key, title, values, values.map(label))
        fun toggle(key: String, title: Int) = Option(key, title, listOf(false, true),
            listOf(host.getString(R.string.track_off), host.getString(R.string.setting_on)))
        val options = if (prefs == null) emptyList() else listOf(
            numbers("scale", R.string.interface_size, listOf(90, 100, 110)) { scale.format(it / 100.0) },
            numbers("columns", R.string.row_size, listOf(4, 5, 6)) { NumberFormat.getIntegerInstance(locale).format(it) },
            numbers("speed", R.string.default_rate, listOf(75, 100, 125, 150, 175)) { speed.format(arrayOf(it / 100.0)) },
            toggle("captions", R.string.default_captions),
            toggle("sponsorblock", R.string.sponsorblock),
            toggle("dearrow", R.string.dearrow),
            toggle("reduced_motion", R.string.reduce_motion)
        )
        fun current(item: Option) = item.values.indexOf(prefs?.get(item.key))
        val rows = options.map { item ->
            host.getString(R.string.setting_summary, host.getString(item.title), item.labels[current(item)])
        } + host.getString(R.string.device_settings)
        val title = viewer.ifEmpty { host.getString(R.string.settings) }
        val menu = AlertDialog.Builder(host).setTitle(title).choices(rows.toTypedArray()) { _, index ->
            if (index == options.size || prefs == null) {
                device()
                return@choices
            }
            val item = options[index]
            val selected = current(item)
            val picker = AlertDialog.Builder(host).setTitle(item.title)
                .setOnCancelListener { show(viewer, prefs, index) }
                .checkedChoices(item.labels.toTypedArray(), selected) { dialog, choice ->
                    dialog.dismiss()
                    if (choice == selected) {
                        show(viewer, prefs, index)
                        return@checkedChoices
                    }
                    val next = JSONObject(prefs.toString()).put(item.key, item.values[choice])
                    sheet = AlertDialog.Builder(host).setMessage(R.string.setting_saving).setCancelable(false).show()
                    save(next) { saved ->
                        if (ticket == generation) {
                            sheet?.dismiss()
                            if (saved) show(viewer, next, index)
                            else sheet = AlertDialog.Builder(host).setMessage(R.string.storage_error)
                                .setOnCancelListener { show(viewer, prefs, index) }
                                .setPositiveButton(android.R.string.ok) { _, _ -> show(viewer, prefs, index) }.show()
                        }
                    }
                }.show()
            sheet = picker
            picker.listView.setSelection(selected)
        }.show()
        sheet = menu
        menu.listView.setSelection(focus)
    }
}
