package os.yaai.tv

import android.app.Activity
import android.app.AlertDialog
import android.icu.text.MessageFormat
import android.view.inputmethod.EditorInfo
import android.widget.EditText
import android.icu.text.NumberFormat
import org.json.JSONObject

// screen: docs/screens/tv-home.screen.md#preferences
internal data class HomeCategory(val key: String, val title: String, val visible: Boolean) {
    val library get() = ':' in key
}

internal fun categories(host: Activity, prefs: JSONObject?): List<HomeCategory> {
    val rows = prefs?.getJSONArray("categories") ?: return emptyList()
    return List(rows.length()) { index ->
        val row = rows.getJSONObject(index)
        val key = row.getString("key")
        val title = if (!row.isNull("label")) row.getString("label") else host.getString(when (key) {
            "resume" -> R.string.resume
            "youtube" -> R.string.youtube
            "subscriptions" -> R.string.yt_subscriptions
            "later" -> R.string.yt_later
            "recent" -> R.string.recent
            "watched" -> R.string.watched
            "music" -> R.string.music
            else -> error("Unknown category")
        })
        HomeCategory(key, title, row.getBoolean("visible"))
    }
}

internal class ViewerSettings(
    private val host: Activity,
    private val device: () -> Unit,
    private val worker: java.util.concurrent.Executor,
    private val save: (JSONObject, (Boolean) -> Unit) -> Unit
) {
    private var sheet: AlertDialog? = null
    private var generation = 0L
    private var mainOptions = 0

    fun close() {
        generation++
        sheet?.dismiss()
        sheet = null
    }

    private class Option(val key: String, val title: Int, val values: List<Any>, val labels: List<String>)

    private fun subtitleLanguage(saved: String, locale: java.util.Locale, device: String): Option {
        val order = java.text.Collator.getInstance(locale)
        val languages = java.util.Locale.getISOLanguages().filter { it.length == 2 }
            .associateWith { java.util.Locale.forLanguageTag(it).getDisplayLanguage(locale) }
            .entries.sortedWith { a, b -> order.compare(a.value, b.value) }
        val values = (listOf("", saved, locale.language).filter { it.length == 2 || it.isEmpty() } + languages.map { it.key }).distinct()
        val names = languages.associate { it.key to it.value }
        return Option("subtitle_language", R.string.subtitle_language, values, values.map {
            if (it.isEmpty()) device else names[it] ?: it
        })
    }

    fun show(viewer: String, prefs: JSONObject?, focus: Int = 0, youtube: Boolean = false) {
        close()
        val ticket = generation
        val locale = host.resources.configuration.locales[0]
        val scale = NumberFormat.getPercentInstance(locale)
        val speed = MessageFormat(host.getString(R.string.rate_label), locale)
        fun numbers(key: String, title: Int, values: List<Int>, label: (Int) -> String) =
            Option(key, title, values, values.map(label))
        fun toggle(key: String, title: Int) = Option(key, title, listOf(false, true),
            listOf(host.getString(R.string.track_off), host.getString(R.string.setting_on)))
        val options = if (prefs == null) emptyList() else if (youtube) listOf(
            toggle("sponsorblock", R.string.sponsorblock),
            toggle("dearrow", R.string.dearrow)
        ) else listOf(
            numbers("scale", R.string.interface_size, listOf(90, 100, 110)) { scale.format(it / 100.0) },
            numbers("columns", R.string.row_size, listOf(4, 5, 6)) { NumberFormat.getIntegerInstance(locale).format(it) },
            numbers("speed", R.string.default_rate, listOf(75, 100, 125, 150, 175)) { speed.format(arrayOf(it / 100.0)) },
            toggle("captions", R.string.default_captions),
            toggle("liquid_glass", R.string.liquid_glass),
            toggle("reduced_motion", R.string.reduce_motion),
            prefs.getString("subtitle_language").let { code ->
                val name = if (code.isEmpty()) host.getString(R.string.device_language)
                    else java.util.Locale.forLanguageTag(code).getDisplayLanguage(locale)
                Option("subtitle_language", R.string.subtitle_language, listOf(code), listOf(name))
            },
            numbers("subtitle_scale", R.string.subtitle_size, listOf(80, 100, 120)) { scale.format(it / 100.0) }
        )
        fun current(item: Option) = item.values.indexOf(prefs?.get(item.key))
        val rows = options.map { item ->
            host.getString(R.string.setting_summary, host.getString(item.title), item.labels[current(item)])
        } + when {
            youtube -> emptyList()
            prefs == null -> listOf(host.getString(R.string.device_settings))
            else -> listOf(host.getString(R.string.youtube), host.getString(R.string.categories), host.getString(R.string.device_settings))
        }
        val title = if (youtube) host.getString(R.string.youtube) else viewer.ifEmpty { host.getString(R.string.settings) }
        val builder = AlertDialog.Builder(host).setTitle(title)
        if (youtube) builder.setOnCancelListener { show(viewer, prefs, focus = mainOptions) }
        else mainOptions = options.size
        val menu = builder.choices(rows.toTypedArray()) { _, index ->
            if ((!youtube && index == rows.lastIndex) || prefs == null) {
                device()
                return@choices
            }
            if (index == options.size) {
                show(viewer, prefs, youtube = true)
                return@choices
            }
            if (index == options.size + 1) {
                manage(viewer, prefs, index, 0)
                return@choices
            }
            fun pick(item: Option) {
                val selected = current(item)
                val picker = AlertDialog.Builder(host).setTitle(item.title)
                    .setOnCancelListener { show(viewer, prefs, index, youtube) }
                    .checkedChoices(item.labels.toTypedArray(), selected) { dialog, choice ->
                        dialog.dismiss()
                        if (choice == selected) {
                            show(viewer, prefs, index, youtube)
                            return@checkedChoices
                        }
                        val next = JSONObject(prefs.toString()).put(item.key, item.values[choice])
                        persist(ticket, next) { show(viewer, if (it) next else prefs, index, youtube) }
                    }.show()
                sheet = picker
                picker.listView.restoreRow(selected)
            }
            val item = options[index]
            if (item.key != "subtitle_language") pick(item)
            else {
                val saved = prefs.getString(item.key)
                val deviceLabel = host.getString(R.string.device_language)
                sheet = AlertDialog.Builder(host).setMessage(R.string.track_loading)
                    .setOnCancelListener { show(viewer, prefs, index) }.show()
                worker.execute {
                    val choices = subtitleLanguage(saved, locale, deviceLabel)
                    host.runOnUiThread {
                        if (ticket == generation && !host.isDestroyed) {
                            sheet?.dismiss()
                            pick(choices)
                        }
                    }
                }
            }
        }.show()
        sheet = menu
        menu.listView.restoreRow(focus)
    }

    private fun persist(ticket: Long, next: JSONObject, done: (Boolean) -> Unit) {
        sheet = AlertDialog.Builder(host).setMessage(R.string.setting_saving).setCancelable(false).show()
        save(next) { saved ->
            if (ticket == generation) {
                sheet?.dismiss()
                if (saved) done(true)
                else sheet = AlertDialog.Builder(host).setMessage(R.string.storage_error)
                    .setOnCancelListener { done(false) }
                    .setNegativeButton(R.string.cancel) { _, _ -> done(false) }
                    .setPositiveButton(R.string.retry) { _, _ -> persist(ticket, next, done) }.show()
            }
        }
    }

    // screen: docs/screens/tv-home.screen.md#library
    fun libraryOptions(prefs: JSONObject, key: String, name: String, open: () -> Unit) {
        close()
        val items = categories(host, prefs)
        val index = items.indexOfFirst { it.key == key }
        val action = if (index < 0) R.string.pin_library else R.string.unpin_library
        val actions = arrayOf(host.getString(R.string.open_item), host.getString(action))
        sheet = AlertDialog.Builder(host).setTitle(name).choices(actions) { _, choice ->
            if (choice == 0) {
                open()
                return@choices
            }
            val next = JSONObject(prefs.toString())
            val rows = next.getJSONArray("categories")
            when {
                index >= 0 -> rows.remove(index)
                items.count { it.library } >= 8 -> {
                    sheet = AlertDialog.Builder(host).setMessage(R.string.pin_limit)
                        .setPositiveButton(android.R.string.ok, null).show()
                    return@choices
                }
                else -> {
                    val title = name.filterNot { it.isISOControl() }.trim()
                    val end = title.offsetByCodePoints(0, minOf(32, title.codePointCount(0, title.length)))
                    rows.put(JSONObject().put("key", key).put("label", title.substring(0, end).trim()).put("visible", true))
                }
            }
            persist(generation, next) {}
        }.show()
    }

    private fun manage(viewer: String, prefs: JSONObject, parent: Int, focus: Int) {
        val items = categories(host, prefs)
        val labels = items.map {
            if (it.visible) it.title else host.getString(R.string.setting_summary, it.title, host.getString(R.string.hidden_category))
        }
        sheet = AlertDialog.Builder(host).setTitle(R.string.categories)
            .setOnCancelListener { show(viewer, prefs, parent) }
            .choices(labels.toTypedArray()) { _, index ->
                val item = items[index]
                val next = JSONObject(prefs.toString())
                val rows = next.getJSONArray("categories")
                val row = rows.getJSONObject(index)
                val actions = buildList {
                    if (!item.visible) add(R.string.show_category)
                    else if (item.library || items.count { it.visible && !it.library } > 1) add(R.string.hide_category)
                    if (index > 0) add(R.string.queue_up)
                    if (index < items.lastIndex) add(R.string.queue_down)
                    add(R.string.rename_category)
                    if (item.library) add(R.string.unpin_library)
                    else if (!row.isNull("label")) add(R.string.restore_category)
                }
                fun back() = manage(viewer, prefs, parent, index)
                fun commit(position: Int = index) = persist(generation, next) {
                    if (it) manage(viewer, next, parent, position) else back()
                }
                sheet = AlertDialog.Builder(host).setTitle(item.title)
                    .setOnCancelListener { back() }
                    .choices(actions.map { host.getString(it) }.toTypedArray()) { _, choice ->
                        when (val action = actions[choice]) {
                            R.string.queue_up, R.string.queue_down -> {
                                val to = if (action == R.string.queue_up) index - 1 else index + 1
                                rows.put(index, rows.getJSONObject(to)).put(to, row)
                                commit(to)
                            }
                            R.string.rename_category -> rename(item.title, ::back) {
                                row.put("label", it)
                                commit()
                            }
                            R.string.unpin_library -> {
                                rows.remove(index)
                                commit(index.coerceAtMost(rows.length() - 1))
                            }
                            R.string.restore_category -> {
                                row.put("label", JSONObject.NULL)
                                commit()
                            }
                            else -> {
                                row.put("visible", !item.visible)
                                commit()
                            }
                        }
                    }.show()
            }.show().also { it.listView.restoreRow(focus) }
    }

    private fun rename(title: String, back: () -> Unit, accept: (String) -> Unit) {
        val field = EditText(host).apply {
            setSingleLine()
            setText(title)
            setSelectAllOnFocus(true)
            imeOptions = EditorInfo.IME_ACTION_DONE or EditorInfo.IME_FLAG_NO_PERSONALIZED_LEARNING
        }
        val dialog = AlertDialog.Builder(host).setTitle(R.string.rename_category).setView(field)
            .setNegativeButton(R.string.cancel) { _, _ -> back() }
            .setOnCancelListener { back() }
            .setPositiveButton(R.string.save, null).show()
        sheet = dialog
        val button = dialog.getButton(AlertDialog.BUTTON_POSITIVE)
        button.setOnClickListener {
            val value = field.text.toString().trim()
            if (value.codePointCount(0, value.length) !in 1..32 || value.any { it.isISOControl() }) {
                field.error = host.getString(R.string.label_error)
            } else {
                dialog.dismiss()
                accept(value)
            }
        }
        field.setOnEditorActionListener { _, action, _ -> action == EditorInfo.IME_ACTION_DONE && button.performClick() }
    }
}
