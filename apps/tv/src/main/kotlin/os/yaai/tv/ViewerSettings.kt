package os.yaai.tv

import android.app.Activity
import android.app.AlertDialog
import android.view.inputmethod.EditorInfo
import android.widget.EditText
import android.icu.text.NumberFormat
import org.json.JSONArray
import org.json.JSONObject

// screen: docs/screens/tv-settings.screen.md#behaviours
internal fun shelfOrder(prefs: JSONObject?, scope: String): List<String> {
    val keys = prefs?.optJSONObject("shelf_orders")?.optJSONArray(scope) ?: return emptyList()
    return List(keys.length()) { keys.getString(it) }
}

internal fun List<String>.rank(key: String) = indexOf(key).takeIf { it >= 0 } ?: size

// screen: docs/screens/tv-home.screen.md#preferences
internal data class HomeCategory(val key: String, val title: String, val visible: Boolean) {
    val library get() = ':' in key
}

internal fun categories(host: android.content.Context, prefs: JSONObject?): List<HomeCategory> {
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

// screen: docs/screens/tv-settings.screen.md
internal enum class ViewerColor(val key: String, val label: Int, val color: Int, val style: Int) {
    SEA("sea", R.string.color_sea, R.color.sea_glass, R.style.PrimarySea),
    SKY("sky", R.string.color_sky, R.color.sky, R.style.PrimarySky),
    LILAC("lilac", R.string.color_lilac, R.color.lilac, R.style.PrimaryLilac),
    ROSE("rose", R.string.color_rose, R.color.rose, R.style.PrimaryRose),
    AMBER("amber", R.string.color_amber, R.color.amber, R.style.PrimaryAmber),
    CORAL("coral", R.string.color_coral, R.color.accent_coral, R.style.PrimaryCoral),
    ORANGE("orange", R.string.color_orange, R.color.accent_orange, R.style.PrimaryOrange),
    LIME("lime", R.string.color_lime, R.color.accent_lime, R.style.PrimaryLime),
    MINT("mint", R.string.color_mint, R.color.accent_mint, R.style.PrimaryMint),
    TEAL("teal", R.string.color_teal, R.color.accent_teal, R.style.PrimaryTeal),
    BLUE("blue", R.string.color_blue, R.color.accent_blue, R.style.PrimaryBlue),
    VIOLET("violet", R.string.color_violet, R.color.accent_violet, R.style.PrimaryViolet),
    PINK("pink", R.string.color_pink, R.color.accent_pink, R.style.PrimaryPink),
    SLATE("slate", R.string.color_slate, R.color.accent_slate, R.style.PrimarySlate);

    companion object {
        fun from(prefs: JSONObject?) = entries.firstOrNull { it.key == prefs?.optString("primary_color") } ?: SEA
    }
}

internal class ViewerSettings(
    private val host: Activity,
    private val updates: () -> Unit,
    private val device: () -> Unit,
    private val profile: () -> Unit,
    private val services: (Boolean, Boolean) -> Unit,
    private val restore: () -> Unit,
    private val worker: java.util.concurrent.Executor,
    private val labelsContext: android.content.Context = host,
    private val renameViewer: (String, (Boolean) -> Unit) -> Unit,
    private val youtube: (Boolean) -> Unit = {},
    private val twitch: (Boolean) -> Unit = {},
    private val remote: LanRemote? = null,
    private val save: (JSONObject, (Boolean) -> Unit) -> Unit
) {
    private var sheet: AlertDialog? = null
    private var generation = 0L
    private var page: SettingsPage? = null
    private var scale = 1f
    private var primary = ViewerColor.SEA
    var saving = false
        private set
    val visible get() = page != null
    fun returnToParent() {
        if (saving) close() else page?.returnToParent()
    }
    fun focus() = page?.focus()

    fun close() {
        generation++
        remote?.onChange = null
        saving = false
        sheet?.dismiss()
        sheet = null
        page?.let {
            page = null
            it.close()
            restore()
        }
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

    private enum class Group(val title: Int, val icon: Int) {
        APPEARANCE(R.string.appearance, R.drawable.player_tv),
        PLAYBACK(R.string.playback, R.drawable.player_play),
        SUBTITLES(R.string.subtitles, R.drawable.player_subtitles),
        CATEGORIES(R.string.categories, R.drawable.player_playlist_4),
        SHELVES(R.string.shelf_order, R.drawable.player_playlist_4),
        YOUTUBE(R.string.youtube, R.drawable.player_playlist),
        SERVICES(R.string.connected_services, R.drawable.player_server),
        EDIT(R.string.edit_profile, R.drawable.vision_icon_user),
        PROFILE(R.string.switch_profile, R.drawable.player_queue),
        PROJECTOR(R.string.projector, R.drawable.player_tv),
        HOME_APP(R.string.home_app, R.drawable.player_tv),
        SLEEP(R.string.sleep_timer, R.drawable.vision_icon_watch_later),
        UPDATES(R.string.check_updates, R.drawable.tv_update),
        REMOTE(R.string.lan_remote, R.drawable.player_server),
        DEVICE(R.string.device_settings, R.drawable.player_equalizer)
    }

    private fun display(title: String, rows: List<SettingRow>, focus: Int, back: () -> Unit,
                        checked: Int? = null, viewer: String? = null, caption: ((Int) -> SubtitleLook)? = null,
                        face: Int? = null, activate: (Int) -> Unit) {
        generation++
        remote?.onChange = null
        saving = false
        sheet?.dismiss()
        sheet = null
        val screen = page ?: SettingsPage(host).also { page = it }
        screen.primary = primary.color
        screen.display(title, rows, focus, scale, back, viewer, checked, caption, face) { if (!saving) activate(it) }
    }

    private var projector = false

    fun detectProjector() {
        worker.execute {
            val available = host.projectionTools().isNotEmpty()
            host.runOnUiThread { if (!host.isDestroyed) projector = available }
        }
    }

    // screen: docs/screens/tv-settings.screen.md#projector-and-inputs
    private fun projection(viewer: String, prefs: JSONObject?, parent: Int) {
        val ticket = generation
        worker.execute {
            val tools = host.projectionTools()
            host.runOnUiThread {
                if (ticket != generation || host.isDestroyed) return@runOnUiThread
                if (tools.isEmpty()) {
                    projector = false
                    show(viewer, prefs, parent)
                    return@runOnUiThread
                }
                val rows = tools.map { SettingRow(it.name?.takeIf(String::isNotBlank) ?: labelsContext.getString(it.label)) }
                display(labelsContext.getString(R.string.projector), rows, 0, { show(viewer, prefs, parent) }) { choice ->
                    val tool = tools[choice]
                    when {
                        tool.input != null -> switchInput(tool, viewer, prefs, parent)
                        tool.label == R.string.auto_keystone -> {
                            sheet = AlertDialog.Builder(host).setTitle(tool.label).setMessage(R.string.keystone_warning)
                                .setNegativeButton(R.string.cancel, null)
                                .setPositiveButton(R.string.open_item) { _, _ -> host.openSystem(tool.intent) }
                                .show()
                        }
                        else -> host.openSystem(tool.intent)
                    }
                }
            }
        }
    }

    private fun switchInput(tool: ProjectionTool, viewer: String, prefs: JSONObject?, parent: Int) {
        val ticket = generation
        worker.execute {
            val port = host.projectionTools().firstOrNull { it.input == tool.input }
            host.runOnUiThread {
                if (ticket != generation || host.isDestroyed || !host.hasWindowFocus()) return@runOnUiThread
                if (port == null) projection(viewer, prefs, parent) else host.openSystem(port.intent)
            }
        }
    }

    fun show(viewer: String, prefs: JSONObject?, focus: Int = 0) {
        primary = ViewerColor.from(prefs)
        scale = (prefs?.optInt("scale", 100) ?: 100) / 100f
        val groups = Group.entries.filter {
            when (it) {
                Group.PROJECTOR -> projector
                Group.DEVICE, Group.HOME_APP, Group.UPDATES, Group.SLEEP -> true
                Group.REMOTE -> remote != null
                else -> prefs != null
            }
        }
        val rows = groups.map { group ->
            val value = if (group == Group.SLEEP) SleepTimer.label(labelsContext) else if (group == Group.REMOTE) labelsContext.getString(
                if (remote?.enabled == true) R.string.setting_on else R.string.setting_off) else null
            SettingRow(labelsContext.getString(group.title), value, icon = group.icon,
                opens = group !in listOf(Group.DEVICE, Group.HOME_APP, Group.REMOTE))
        }
        display(labelsContext.getString(R.string.settings), rows, focus, ::close, viewer = viewer, face = prefs?.optInt("avatar", 0)) { index ->
            when (val group = groups[index]) {
                Group.SHELVES -> if (prefs != null) scopes(viewer, prefs, 0)
                Group.PROJECTOR -> projection(viewer, prefs, index)
                Group.HOME_APP -> host.chooseHome()
                Group.SLEEP -> {
                    val selected = SleepTimer.selected(host)
                    val times = (0..10).map { hours ->
                        SettingRow(when (hours) {
                            0 -> labelsContext.getString(R.string.setting_off)
                            1 -> labelsContext.getString(R.string.sleep_hour)
                            else -> labelsContext.getString(R.string.sleep_hours, hours)
                        })
                    }
                    display(labelsContext.getString(R.string.sleep_timer), times, selected,
                        { show(viewer, prefs, index) }, selected) { hours ->
                        SleepTimer.set(host, hours)
                        show(viewer, prefs, index)
                        if (hours != 0) android.widget.Toast.makeText(host, R.string.sleep_notice, android.widget.Toast.LENGTH_LONG).show()
                    }
                }
                Group.UPDATES -> updates()
                Group.DEVICE -> device()
                Group.REMOTE -> remote?.toggle()
                Group.EDIT -> if (prefs != null) edit(viewer, prefs, 0)
                Group.PROFILE -> { close(); profile() }
                Group.SERVICES -> connections(viewer, prefs, index)
                Group.CATEGORIES -> if (prefs != null) manage(viewer, prefs, index, 0)
                else -> if (prefs != null) options(viewer, prefs, group, 0)
            }
        }
        remote?.onChange = { show(viewer, prefs, groups.indexOf(Group.REMOTE)) }
    }

    // screen: docs/screens/tv-settings.screen.md
    fun connections(viewer: String, prefs: JSONObject?, focus: Int = Group.SERVICES.ordinal, selected: Int = 0) {
        primary = ViewerColor.from(prefs)
        scale = (prefs?.optInt("scale", 100) ?: 100) / 100f
        val names = listOf(R.string.plex, R.string.jellyfin, R.string.youtube, R.string.streams_twitch)
        val rows = names.map { SettingRow(labelsContext.getString(it), icon = R.drawable.player_server, opens = true) }
        display(labelsContext.getString(R.string.connected_services), rows, selected, { show(viewer, prefs, focus) }) { index ->
            // screen: docs/screens/youtube-library.screen.md#tv-connection
            val videos = names[index] == R.string.youtube || names[index] == R.string.streams_twitch
            val entry = if (videos) R.string.connect else R.string.pair_manage
            val actions = listOf(entry, R.string.disconnect).map { SettingRow(labelsContext.getString(it), opens = true) }
            fun choose(disconnect: Boolean) {
                close()
                when (names[index]) {
                    R.string.youtube -> youtube(disconnect)
                    R.string.streams_twitch -> twitch(disconnect)
                    else -> services(index == 0, disconnect)
                }
            }
            display(rows[index].title, actions, 0, { connections(viewer, prefs, focus, index) }) { action ->
                if (action == 0) {
                    choose(false)
                } else {
                    sheet = android.app.AlertDialog.Builder(host).setTitle(rows[index].title)
                        .setMessage(R.string.disconnect).setNegativeButton(R.string.cancel, null)
                        .setPositiveButton(R.string.disconnect) { _, _ -> choose(true) }.show()
                }
            }
        }
    }

    // screen: docs/screens/tv-settings.screen.md#edit-profile
    private fun edit(viewer: String, prefs: JSONObject, focus: Int) {
        primary = ViewerColor.from(prefs)
        val face = prefs.optInt("avatar", 0)
        val rows = listOf(
            SettingRow(labelsContext.getString(R.string.rename_profile), opens = true),
            SettingRow(labelsContext.getString(R.string.avatar), opens = true),
            SettingRow(labelsContext.getString(R.string.primary_color), labelsContext.getString(primary.label), opens = true)
        )
        display(labelsContext.getString(R.string.edit_profile), rows, focus,
            { show(viewer, prefs, Group.EDIT.ordinal) }, viewer = viewer, face = face) { index ->
            fun back() = edit(viewer, prefs, index)
            fun commit(key: String, value: Any) {
                val next = JSONObject(prefs.toString()).put(key, value)
                persist(generation, next) { edit(viewer, if (it) next else prefs, index) }
            }
            when (index) {
                0 -> rename(viewer, ::back, profileName = true) { name ->
                    if (name == viewer) back()
                    else submit(generation, { renameViewer(name, it) }) { edit(if (it) name else viewer, prefs, index) }
                }
                1 -> sheet = labelsContext.avatarPicker(face, primary.color, scale) {
                    if (it == face) back() else commit("avatar", it)
                }
                else -> pickColor(face, ::back) { commit("primary_color", it.key) }
            }
        }
    }

    private fun pickColor(face: Int, back: () -> Unit, choose: (ViewerColor) -> Unit) {
        val colors = ViewerColor.entries.map { SettingRow(labelsContext.getString(it.label), swatch = it.color) }
        display(labelsContext.getString(R.string.primary_color), colors, primary.ordinal, back, primary.ordinal, face = face) {
            if (it == primary.ordinal) back() else choose(ViewerColor.entries[it])
        }
    }

    private fun options(viewer: String, prefs: JSONObject, group: Group, focus: Int) {
        primary = ViewerColor.from(prefs)
        scale = prefs.getInt("scale") / 100f
        val locale = labelsContext.resources.configuration.locales[0]
        val percent = NumberFormat.getPercentInstance(locale)
        val number = NumberFormat.getNumberInstance(locale)
        fun numbers(key: String, title: Int, values: List<Int>, label: (Int) -> String) =
            Option(key, title, values, values.map(label))
        fun toggle(key: String, title: Int) = Option(key, title, listOf(false, true),
            listOf(labelsContext.getString(R.string.setting_off), labelsContext.getString(R.string.setting_on)))
        val items = when (group) {
            Group.APPEARANCE -> listOf(
                numbers("scale", R.string.interface_size, listOf(90, 100, 110)) { percent.format(it / 100.0) },
                Option("columns", R.string.row_size, listOf(4, 5, 6),
                    listOf(R.string.size_large, R.string.size_standard, R.string.size_compact).map { labelsContext.getString(it) }),
                toggle("liquid_glass", R.string.liquid_glass),
                toggle("reduced_motion", R.string.reduce_motion),
                Option("primary_color", R.string.primary_color, ViewerColor.entries.map { it.key },
                    ViewerColor.entries.map { labelsContext.getString(it.label) })
            )
            Group.YOUTUBE -> listOf(toggle("sponsorblock", R.string.sponsorblock), toggle("dearrow", R.string.dearrow))
            Group.PLAYBACK -> listOf(
                numbers("speed", R.string.default_rate, listOf(75, 100, 125, 150, 175)) {
                    labelsContext.getString(R.string.rate_label, number.format(it / 100.0))
                }
            )
            // screen: docs/screens/tv-settings.screen.md#subtitles
            Group.SUBTITLES -> listOf(
                toggle("captions", R.string.default_captions),
                prefs.getString("subtitle_language").let { code ->
                    val name = if (code.isEmpty()) labelsContext.getString(R.string.device_language)
                        else java.util.Locale.forLanguageTag(code).getDisplayLanguage(locale)
                    Option("subtitle_language", R.string.subtitle_language, listOf(code), listOf(name))
                },
                numbers("subtitle_scale", R.string.subtitle_size, CAPTION_SIZES) { percent.format(it / 100.0) }
            ) + SUBTITLE_CHOICES.map { choice ->
                Option(choice.key, choice.title, choice.values, choice.labels.map(labelsContext::getString))
            }
            else -> return
        }
        val look = SubtitleLook.from(prefs)
        fun current(item: Option) = when {
            item.key == "primary_color" -> primary.ordinal
            prefs.has(item.key) -> item.values.indexOf(prefs.get(item.key))
            else -> item.values.indexOf(look.stored()[item.key])
        }
        val sample: ((Int) -> SubtitleLook)? = if (group == Group.SUBTITLES) { _ -> look } else null
        val rows = items.map { item ->
            SettingRow(labelsContext.getString(item.title), item.labels[current(item)], group.icon,
                opens = item.values.first() !is Boolean)
        }
        display(labelsContext.getString(group.title), rows, focus, { show(viewer, prefs, group.ordinal) },
            caption = sample) { index ->
            fun back() = options(viewer, prefs, group, index)
            fun change(item: Option, choice: Int) {
                if (choice == current(item)) return back()
                val next = JSONObject(prefs.toString()).put(item.key, item.values[choice])
                persist(generation, next) { options(viewer, if (it) next else prefs, group, index) }
            }
            fun pick(item: Option) {
                val selected = current(item)
                val choices = item.labels.map { SettingRow(it, icon = rows[index].icon) }
                val preview = if (sample != null && item.key in look.stored()) lookPreview(look, item.key, item.values) else null
                display(rows[index].title, choices, selected, ::back, selected, caption = preview) { change(item, it) }
            }
            val item = items[index]
            when {
                item.values.first() is Boolean -> change(item, 1 - current(item))
                item.key == "primary_color" -> pickColor(prefs.optInt("avatar", 0), ::back) { change(item, it.ordinal) }
                item.key != "subtitle_language" -> pick(item)
                else -> {
                    val ticket = generation
                    val saved = prefs.getString(item.key)
                    val deviceLabel = labelsContext.getString(R.string.device_language)
                    worker.execute {
                        val choices = subtitleLanguage(saved, locale, deviceLabel)
                        host.runOnUiThread {
                            if (ticket == generation && !host.isDestroyed) pick(choices)
                        }
                    }
                }
            }
        }
    }

    private fun persist(ticket: Long, next: JSONObject, done: (Boolean) -> Unit) =
        submit(ticket, { save(next, it) }, done)

    private fun submit(ticket: Long, write: ((Boolean) -> Unit) -> Unit, done: (Boolean) -> Unit) {
        val pending = Runnable {
            if (ticket == generation && !host.isDestroyed) {
                page?.pending(labelsContext.getString(R.string.setting_saving))
            }
        }
        saving = true
        host.window.decorView.postDelayed(pending, 250)
        write { saved ->
            host.window.decorView.removeCallbacks(pending)
            if (ticket == generation) {
                saving = false
                sheet?.dismiss()
                if (saved) done(true)
                else if (page != null) {
                    val rows = listOf(R.string.retry, R.string.cancel).map { SettingRow(labelsContext.getString(it)) }
                    display(labelsContext.getString(R.string.storage_error), rows, 0, { done(false) }) {
                        if (it == 0) submit(generation, write, done) else done(false)
                    }
                } else sheet = AlertDialog.Builder(labelsContext).setMessage(R.string.storage_error)
                    .setOnCancelListener { done(false) }
                    .setNegativeButton(R.string.cancel) { _, _ -> done(false) }
                    .setPositiveButton(R.string.retry) { _, _ -> submit(ticket, write, done) }.show()
            }
        }
    }

    // screen: docs/screens/tv-home.screen.md#library
    fun libraryOptions(prefs: JSONObject, key: String, name: String, open: () -> Unit) {
        close()
        val items = categories(labelsContext, prefs)
        val index = items.indexOfFirst { it.key == key }
        val action = if (index < 0) R.string.pin_library else R.string.unpin_library
        val actions = arrayOf(labelsContext.getString(R.string.open_item), labelsContext.getString(action))
        sheet = AlertDialog.Builder(labelsContext).setTitle(name).choices(actions) { _, choice ->
            if (choice == 0) {
                open()
                return@choices
            }
            val next = JSONObject(prefs.toString())
            val rows = next.getJSONArray("categories")
            when {
                index >= 0 -> rows.remove(index)
                items.count { it.library } >= 8 -> {
                    sheet = AlertDialog.Builder(labelsContext).setMessage(R.string.pin_limit)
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

    val discovered = mutableMapOf<String, LinkedHashMap<String, String>>()

    // screen: docs/screens/tv-settings.screen.md#behaviours
    private fun scopes(viewer: String, prefs: JSONObject, focus: Int) {
        val scopes = listOf("home" to R.string.yt_home, "library" to R.string.library,
            "videos" to R.string.channel_videos, "live" to R.string.streams)
        val rows = scopes.map { SettingRow(labelsContext.getString(it.second), opens = true) }
        display(labelsContext.getString(R.string.shelf_order), rows, focus,
            { show(viewer, prefs, Group.SHELVES.ordinal) }) { index ->
            reorder(viewer, prefs, scopes[index].first, rows[index].title, index, 0)
        }
    }

    private fun reorder(viewer: String, prefs: JSONObject, scope: String, title: String, parent: Int, focus: Int) {
        val labels = linkedMapOf<String, String>()
        fun label(key: String, id: Int) { labels[key] = labelsContext.getString(id) }
        if (scope == "home" || scope == "library") {
            label("library:resume", R.string.resume)
            label("library:for_you", R.string.for_you)
            label("library:recent", R.string.recent)
        }
        if (scope == "home") label("streams:history", R.string.streams_history)
        if (scope == "videos" || scope == "home") label("later", R.string.yt_later)
        if (scope == "live") {
            label("HISTORY", R.string.streams_history)
            label("FOLLOWING", R.string.streams_following)
            label("GAMES", R.string.streams_games)
            label("POPULAR", R.string.streams_popular)
            label("DISCOVERY", R.string.streams_discovery)
        }
        labels.putAll(discovered[scope].orEmpty())
        val order = shelfOrder(prefs, scope)
        val keys = labels.keys.sortedBy { order.rank(it) }.take(64).toMutableList()
        val rows = keys.map { SettingRow(labels.getValue(it), opens = keys.size > 1) } +
            SettingRow(labelsContext.getString(R.string.reset_order))
        display(title, rows, focus, { scopes(viewer, prefs, parent) }) { index ->
            fun commit(position: Int) {
                val next = JSONObject(prefs.toString())
                val orders = next.optJSONObject("shelf_orders") ?: JSONObject()
                if (index == keys.size) orders.remove(scope) else orders.put(scope, JSONArray((keys + (order - keys.toSet())).take(64)))
                next.put("shelf_orders", orders)
                persist(generation, next) {
                    reorder(viewer, if (it) next else prefs, scope, title, parent, if (it) position else index)
                }
            }
            if (index == keys.size) commit(0)
            else if (keys.size > 1) {
                val moves = listOf(index - 1 to R.string.queue_up, index + 1 to R.string.queue_down)
                    .filter { it.first in keys.indices }
                display(rows[index].title, moves.map { SettingRow(labelsContext.getString(it.second)) }, 0,
                    { reorder(viewer, prefs, scope, title, parent, index) }) { choice ->
                    val target = moves[choice].first
                    keys.add(target, keys.removeAt(index))
                    commit(target)
                }
            }
        }
    }

    private fun manage(viewer: String, prefs: JSONObject, parent: Int, focus: Int) {
        val items = categories(labelsContext, prefs)
        val categoryRows = items.map { item ->
            val value = if (item.visible) null else labelsContext.getString(R.string.hidden_category)
            SettingRow(item.title, value, R.drawable.player_playlist_4, opens = true)
        }
        display(labelsContext.getString(R.string.categories), categoryRows,
            focus, { show(viewer, prefs, parent) }) { index ->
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
            display(item.title, actions.map { SettingRow(labelsContext.getString(it)) }, 0, ::back) { choice ->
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
            }
        }
    }

    private fun rename(title: String, back: () -> Unit, profileName: Boolean = false, accept: (String) -> Unit) {
        val field = EditText(host).apply {
            setSingleLine()
            if (profileName) {
                inputType = android.text.InputType.TYPE_CLASS_TEXT or android.text.InputType.TYPE_TEXT_VARIATION_PERSON_NAME
                hint = title
            } else {
                setText(title)
                setSelectAllOnFocus(true)
            }
            imeOptions = EditorInfo.IME_ACTION_DONE or EditorInfo.IME_FLAG_NO_PERSONALIZED_LEARNING
        }
        val dialog = AlertDialog.Builder(labelsContext).setTitle(if (profileName) R.string.rename_profile else R.string.rename_category).setView(field)
            .setNegativeButton(R.string.cancel) { _, _ -> back() }
            .setOnCancelListener { back() }
            .setPositiveButton(R.string.save, null).show()
        sheet = dialog
        val button = dialog.getButton(AlertDialog.BUTTON_POSITIVE)
        button.setOnClickListener {
            val value = field.text.toString().trim()
            if (value.codePointCount(0, value.length) !in 1..(if (profileName) 64 else 32) || value.any { it.isISOControl() }) {
                field.error = labelsContext.getString(if (profileName) R.string.profile_name_error else R.string.label_error)
            } else {
                dialog.dismiss()
                accept(value)
            }
        }
        field.setOnEditorActionListener { _, action, _ -> action == EditorInfo.IME_ACTION_DONE && button.performClick() }
    }
}
