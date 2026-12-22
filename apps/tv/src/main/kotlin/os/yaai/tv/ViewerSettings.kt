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

// screen: docs/screens/tv-home.screen.md#for-you
// screen: docs/screens/youtube-home.screen.md#tv-collections
/** Where a shelf without a saved position belongs, from its provider key. Equal families keep arrival order. */
internal fun shelfFamily(key: String, videos: Boolean = false) = when {
    key == "library:resume" -> 0
    key == "streams:history" -> 1
    key == "library:recent" -> 2
    key.startsWith("library:") -> 3
    key == "later" && !videos -> 5
    key.startsWith("tv:") -> 6
    else -> 4
}

/** Saved shelves first in their saved order, then the rest by family. */
internal fun List<String>.rank(key: String, family: Int) = indexOf(key).takeIf { it >= 0 } ?: (size + family)

/** A provider-named shelf seen while browsing, kept so Settings can list it. */
internal data class KnownShelf(val title: String, val family: Int)

// screen: docs/screens/tv-home.screen.md#preferences
/** The Home categories that are sections of Home. The profile store still requires the others in the saved list. */
internal val homeSections = setOf("resume", "recent", "youtube", "later")

/**
 * The sections Home shows and the pinned libraries, each with its position in the stored list.
 * Watch later follows YouTube, and a profile saved with every feed hidden shows them all.
 */
internal fun homeEntries(stored: List<HomeCategory>): List<IndexedValue<HomeCategory>> {
    val feeds = stored.filter { it.visible && it.key in homeSections && it.key != "later" }.map { it.key }
    return stored.withIndex().filter { it.value.library || it.value.key in homeSections }.map { (index, item) ->
        val visible = when {
            item.library -> item.visible
            feeds.isEmpty() -> true
            item.key == "later" -> item.visible && "youtube" in feeds
            else -> item.visible
        }
        IndexedValue(index, item.copy(visible = visible))
    }
}

/** Where a new shelf goes among mounted ones: after its equals, so one family keeps provider order. */
internal fun shelfSlot(mounted: List<Int>, rank: Int) = mounted.indexOfFirst { it > rank }.takeIf { it >= 0 } ?: mounted.size

// screen: docs/screens/tv-home.screen.md#preferences
internal data class HomeCategory(val key: String, val title: String, val visible: Boolean) {
    val library get() = ':' in key
}

internal fun categories(host: android.content.Context, prefs: JSONObject?): List<HomeCategory> {
    val rows = prefs?.getJSONArray("categories") ?: return emptyList()
    return List(rows.length()) { index ->
        val row = rows.getJSONObject(index)
        val key = row.getString("key")
        // Only a pinned library carries a viewer-chosen name. A section uses its shelf heading.
        val title = if (':' in key && !row.isNull("label")) row.getString("label") else host.getString(when (key) {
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

// screen: docs/screens/tv-settings.screen.md#behaviours
internal enum class Service(val title: Int, val key: String, val icon: Int) {
    PLEX(R.string.plex, "plex", R.drawable.player_server),
    JELLYFIN(R.string.jellyfin, "jellyfin", R.drawable.player_server),
    YOUTUBE(R.string.youtube, "youtube", R.drawable.player_playlist),
    TWITCH(R.string.streams_twitch, "twitch", R.drawable.player_live),
    TV(R.string.service_tv, "source", R.drawable.player_tv);

    fun actions(state: JSONObject): List<Int> = when {
        this == TV -> when (state.optString(key)) {
            "none" -> listOf(R.string.source_add)
            "xtream", "m3u" -> listOf(R.string.source_guide, R.string.source_edit,
                R.string.source_replace, R.string.source_delete)
            else -> listOf(R.string.retry)
        }
        state.isNull(key) -> listOf(R.string.retry, R.string.disconnect)
        this == YOUTUBE && state.optBoolean(key) -> listOf(R.string.open_item, R.string.yt_switch_channel, R.string.disconnect)
        state.optBoolean(key) -> listOf(R.string.open_item, R.string.disconnect)
        else -> listOf(R.string.connect)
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
    private val clearSearches: ((Boolean) -> Unit) -> Unit = { it(false) },
    private val youtube: (Boolean) -> Unit = {},
    private val changeChannel: () -> Unit = {},
    private val twitch: (Int) -> Unit = {},
    private val remote: LanRemote? = null,
    private val saver: Screensaver? = null,
    private val readServices: ((JSONObject) -> Unit) -> Unit = { done ->
        done(JSONObject().put("source", "none").put("plex", false).put("jellyfin", false)
            .put("youtube", false).put("twitch", false))
    },
    private val manageTv: (Int, Boolean, () -> Unit) -> Unit = { _, _, _ -> },
    private val save: (JSONObject, (Boolean) -> Unit) -> Unit
) {
    private var sheet: AlertDialog? = null
    private var generation = 0L
    @Volatile private var calibrationTicket: Long? = null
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
        cancelCalibration()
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
        INPUTS(R.string.input_source, R.drawable.player_tv),
        HOME_APP(R.string.home_app, R.drawable.player_tv),
        SAVER(R.string.screensaver, R.drawable.orbit_icon),
        SLEEP(R.string.sleep_timer, R.drawable.vision_icon_watch_later),
        UPDATES(R.string.check_updates, R.drawable.tv_update),
        REMOTE(R.string.lan_remote, R.drawable.player_server),
        DEVICE(R.string.device_settings, R.drawable.player_equalizer)
    }

    private fun display(title: String, rows: List<SettingRow>, focus: Int, back: () -> Unit,
                        checked: Int? = null, viewer: String? = null, caption: ((Int) -> SubtitleLook)? = null,
                        face: Int? = null, activate: (Int) -> Unit) {
        cancelCalibration()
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
    private var inputs = false

    private fun delayLabel(minutes: Int) = if (minutes == 0) labelsContext.getString(R.string.setting_off)
        else labelsContext.getString(R.string.saver_minutes, minutes)

    // screen: docs/screens/tv-settings.screen.md#device-controls
    private fun screensaver(viewer: String, prefs: JSONObject?, parent: Int, focus: Int = 0) {
        val idle = saver ?: return
        val times = idle.delays.map {
            SettingRow(delayLabel(it), icon = R.drawable.orbit_icon)
        }
        val selected = idle.delays.indexOf(idle.minutes)
        val rows = listOf(
            SettingRow(labelsContext.getString(R.string.saver_delay), times[selected].title,
                R.drawable.orbit_icon, opens = true),
            SettingRow(labelsContext.getString(R.string.saver_dim),
                labelsContext.getString(if (idle.dim) R.string.setting_on else R.string.setting_off)),
            SettingRow(labelsContext.getString(R.string.saver_preview), icon = R.drawable.player_play)
        )
        display(labelsContext.getString(R.string.screensaver), rows, focus, { show(viewer, prefs, parent) }) { row ->
            fun restore() = screensaver(viewer, prefs, parent, row)
            when (row) {
                0 -> display(rows.first().title, times, selected, { restore() }, selected) {
                    idle.minutes = idle.delays[it]
                    restore()
                }
                1 -> { idle.dim = !idle.dim; restore() }
                2 -> idle.preview()
            }
        }
    }


    fun detectProjector() {
        worker.execute {
            val tools = host.projectionTools()
            host.runOnUiThread {
                if (host.isDestroyed) return@runOnUiThread
                projector = tools.any { !it.isInput }
                inputs = tools.any { it.isInput }
            }
        }
    }

    // screen: docs/screens/tv-settings.screen.md#projector-and-inputs
    private fun projection(viewer: String, prefs: JSONObject?, parent: Int, group: Group) {
        val ticket = generation
        worker.execute {
            val tools = host.projectionTools().filter { it.isInput == (group == Group.INPUTS) }
            val oneTouch = tools.hasOneTouch()
            host.runOnUiThread {
                if (ticket != generation || host.isDestroyed) return@runOnUiThread
                if (tools.isEmpty()) {
                    if (group == Group.INPUTS) inputs = false else projector = false
                    show(viewer, prefs, parent)
                    return@runOnUiThread
                }
                val rows = tools.mapTo(mutableListOf()) { SettingRow(it.name?.takeIf(String::isNotBlank) ?: labelsContext.getString(it.label)) }
                if (oneTouch) rows.add(SettingRow(labelsContext.getString(R.string.auto_keystone)))
                display(labelsContext.getString(group.title), rows, 0, { show(viewer, prefs, parent) }) { choice ->
                    if (oneTouch && choice == tools.size) {
                        calibrate()
                        return@display
                    }
                    val tool = tools[choice]
                    if (tool.input != null) switchInput(tool, viewer, prefs, parent)
                    else host.openSystem(tool.intent)
                }
            }
        }
    }

    // screen: docs/screens/tv-settings.screen.md#projector-and-inputs
    private fun calibrate() {
        val ticket = ++generation
        calibrationTicket = ticket
        saving = true
        worker.execute {
            if (calibrationTicket != ticket) return@execute
            val accepted = startOneTouch { calibrationTicket == ticket }
            host.runOnUiThread {
                if (calibrationTicket != ticket || host.isDestroyed) return@runOnUiThread
                cancelCalibration()
                if (!accepted) android.widget.Toast.makeText(labelsContext, R.string.keystone_warning,
                    android.widget.Toast.LENGTH_LONG).show()
            }
        }
    }

    fun cancelCalibration() {
        if (calibrationTicket == null) return
        calibrationTicket = null
        saving = false
    }

    private fun switchInput(tool: ProjectionTool, viewer: String, prefs: JSONObject?, parent: Int) {
        val ticket = generation
        worker.execute {
            val port = host.projectionTools().firstOrNull { it.input == tool.input }
            host.runOnUiThread {
                if (ticket != generation || host.isDestroyed || !host.hasWindowFocus()) return@runOnUiThread
                if (port == null) projection(viewer, prefs, parent, Group.INPUTS) else host.openSystem(port.intent)
            }
        }
    }

    fun show(viewer: String, prefs: JSONObject?, focus: Int = 0) {
        primary = ViewerColor.from(prefs)
        scale = (prefs?.optInt("scale", 100) ?: 100) / 100f
        val groups = Group.entries.filter {
            when (it) {
                Group.PROJECTOR -> projector
                Group.INPUTS -> inputs
                Group.DEVICE, Group.HOME_APP, Group.UPDATES, Group.SLEEP -> true
                Group.SAVER -> saver != null
                Group.REMOTE -> remote != null
                else -> prefs != null
            }
        }
        val rows = groups.map { group ->
            val value = when (group) {
                Group.SAVER -> saver?.minutes?.let(::delayLabel)
                Group.SLEEP -> SleepTimer.label(labelsContext)
                Group.REMOTE -> labelsContext.getString(
                    if (remote?.enabled == true) R.string.setting_on else R.string.setting_off)
                else -> null
            }
            SettingRow(labelsContext.getString(group.title), value, icon = group.icon,
                opens = group !in listOf(Group.DEVICE, Group.HOME_APP, Group.REMOTE))
        }
        display(labelsContext.getString(R.string.settings), rows, focus, ::close, viewer = viewer, face = prefs?.optInt("avatar", 0)) { index ->
            when (val group = groups[index]) {
                Group.SHELVES -> if (prefs != null) scopes(viewer, prefs, 0)
                Group.PROJECTOR, Group.INPUTS -> projection(viewer, prefs, index, groups[index])
                Group.HOME_APP -> host.chooseHome()
                Group.SAVER -> screensaver(viewer, prefs, index)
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
                        val ticket = generation
                        saving = true
                        SleepTimer.set(host, hours, worker) { change ->
                            if (ticket != generation || host.isDestroyed) return@set
                            if (change == TimerChange.NEEDS_SETUP) {
                                saving = false
                                page?.checkChoice(SleepTimer.selected(host))
                                sheet = AlertDialog.Builder(labelsContext)
                                    .setTitle(R.string.sleep_service)
                                    .setMessage(R.string.sleep_setup)
                                    .setNegativeButton(R.string.cancel, null)
                                    .setPositiveButton(R.string.settings) { _, _ ->
                                        val accessibility = android.content.Intent(android.provider.Settings.ACTION_ACCESSIBILITY_SETTINGS)
                                        if (!openDestination(accessibility, host::firmwareActivity, launch = host::startActivity))
                                            device()
                                    }.show()
                                return@set
                            }
                            show(viewer, prefs, index)
                            val message = when (change) {
                                TimerChange.SLEEP -> R.string.sleep_player
                                TimerChange.SHUTDOWN -> R.string.sleep_notice
                                TimerChange.FAILED -> R.string.sleep_change_failed
                                else -> return@set
                            }
                            android.widget.Toast.makeText(labelsContext, message, android.widget.Toast.LENGTH_LONG).show()
                        }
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
        val title = labelsContext.getString(R.string.connected_services)
        val back = { show(viewer, prefs, focus) }
        display(title, listOf(SettingRow(labelsContext.getString(R.string.loading))), 0, back) {}
        val ticket = generation
        readServices { state ->
            if (ticket != generation || host.isDestroyed) return@readServices
            val rows = Service.entries.map { service ->
                val value = when {
                    service == Service.TV -> when (state.optString("source")) {
                        "xtream" -> R.string.source_xtream
                        "m3u" -> R.string.source_m3u
                        "none" -> R.string.service_offline
                        else -> R.string.service_unknown
                    }
                    state.isNull(service.key) -> R.string.service_unknown
                    state.optBoolean(service.key) -> R.string.service_connected
                    else -> R.string.service_offline
                }
                SettingRow(labelsContext.getString(service.title), labelsContext.getString(value), service.icon, opens = true)
            }
            display(title, rows, selected, back) { index ->
                val service = Service.entries[index]
                val actions = service.actions(state)
                val choices = actions.map { SettingRow(labelsContext.getString(it), icon = service.icon, opens = true) }
                fun restore() = connections(viewer, prefs, focus, index)
                fun choose(action: Int) {
                    if (service == Service.TV && action != R.string.source_guide) {
                        val current = generation
                        manageTv(action, state.optBoolean("guide")) {
                            if (current == generation && !host.isDestroyed) restore()
                        }
                        return
                    }
                    close()
                    val disconnect = action == R.string.disconnect
                    when (service) {
                        Service.TV -> manageTv(action, false) {}
                        Service.YOUTUBE -> if (action == R.string.yt_switch_channel) changeChannel() else youtube(disconnect)
                        Service.TWITCH -> twitch(action)
                        Service.PLEX, Service.JELLYFIN -> services(service == Service.PLEX, disconnect)
                    }
                }
                display(rows[index].title, choices, 0, ::restore) { position ->
                    val action = actions[position]
                    if (action == R.string.retry) restore()
                    else if (action != R.string.disconnect && action != R.string.source_delete) choose(action)
                    else {
                        sheet = AlertDialog.Builder(host).setTitle(rows[index].title)
                            .setMessage(if (service == Service.TV) R.string.source_remove else R.string.service_disconnect)
                            .setNegativeButton(R.string.cancel, null)
                            .setPositiveButton(action) { _, _ -> choose(action) }.show()
                            .also { it.getButton(AlertDialog.BUTTON_NEGATIVE).requestFocus() }
                    }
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
            SettingRow(labelsContext.getString(R.string.primary_color), labelsContext.getString(primary.label), opens = true),
            SettingRow(labelsContext.getString(R.string.find_clear))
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
                2 -> pickColor(face, ::back) { commit("primary_color", it.key) }
                else -> sheet = AlertDialog.Builder(host).setTitle(R.string.find_clear)
                    .setMessage(labelsContext.getString(R.string.find_clear_confirm, viewer))
                    .setNegativeButton(R.string.cancel, null)
                    .setPositiveButton(R.string.find_clear_action) { _, _ ->
                        submit(generation, clearSearches) { cleared ->
                            edit(viewer, prefs, index)
                            if (cleared) android.widget.Toast.makeText(host, R.string.find_cleared, android.widget.Toast.LENGTH_SHORT).show()
                        }
                    }.show()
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

    val discovered = mutableMapOf<String, LinkedHashMap<String, KnownShelf>>()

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
        val known = linkedMapOf<String, KnownShelf>()
        fun label(key: String, id: Int) { known[key] = KnownShelf(labelsContext.getString(id), shelfFamily(key, videos = scope == "videos")) }
        if (scope == "home" || scope == "library") {
            label("library:resume", R.string.resume)
            label("library:recent", R.string.recent)
            label("library:for_you", R.string.for_you)
        }
        if (scope == "home") label("streams:history", R.string.streams_history)
        if (scope == "home") label("later", R.string.yt_later)
        if (scope == "live") {
            label("HISTORY", R.string.streams_history)
            label("FOLLOWING", R.string.streams_following)
            label("GAMES", R.string.streams_games)
            label("POPULAR", R.string.streams_popular)
            label("DISCOVERY", R.string.streams_discovery)
        }
        known.putAll(discovered[scope].orEmpty())
        if (scope == "videos") {
            label("later", R.string.yt_later)
            lengthShelves.forEach { (name, title) -> label(LENGTH_SHELF + name, title) }
        }
        val order = shelfOrder(prefs, scope)
        val keys = known.keys.sortedBy { order.rank(it, known.getValue(it).family) }.take(64).toMutableList()
        val rows = keys.map { SettingRow(known.getValue(it).title, opens = keys.size > 1) } +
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
        val stored = categories(labelsContext, prefs)
        // Positions in the stored list, which also holds categories that are no longer Home sections.
        val entries = homeEntries(stored)
        val shown = entries.map { it.index }
        val items = entries.map { it.value }
        val youtube = items.any { it.key == "youtube" && it.visible }
        // Pinned libraries keep their own order in the Home list, across the sections between them. Sections follow Shelf order.
        fun neighbours(index: Int) = if (!items[index].library) emptyList() else listOfNotNull(
            (index - 1 downTo 0).firstOrNull { items[it].library }?.let { it to R.string.queue_up },
            (index + 1..items.lastIndex).firstOrNull { items[it].library }?.let { it to R.string.queue_down })
        // Watch later needs the YouTube feed, so it cannot be the only section left.
        val feeds = items.count { it.visible && it.key in homeSections && it.key != "later" }
        fun actions(index: Int) = buildList {
            val item = items[index]
            if (item.key == "later" && !youtube) return@buildList
            if (!item.visible) add(R.string.show_category)
            else if (item.library || item.key == "later" || feeds > 1) add(R.string.hide_category)
            addAll(neighbours(index).map { it.second })
            if (item.library) {
                add(R.string.rename_category)
                add(R.string.unpin_library)
            }
        }
        val categoryRows = items.mapIndexed { index, item ->
            val value = if (item.visible) null else labelsContext.getString(R.string.hidden_category)
            SettingRow(item.title, value, R.drawable.player_playlist_4, opens = actions(index).isNotEmpty())
        }
        display(labelsContext.getString(R.string.categories), categoryRows,
            focus, { show(viewer, prefs, parent) }) { index ->
            val item = items[index]
            val next = JSONObject(prefs.toString())
            val rows = next.getJSONArray("categories")
            val row = rows.getJSONObject(shown[index])
            val neighbours = neighbours(index)
            val actions = actions(index)
            if (actions.isEmpty()) return@display
            fun back() = manage(viewer, prefs, parent, index)
            fun commit(position: Int = index) = persist(generation, next) {
                if (it) manage(viewer, next, parent, position) else back()
            }
            display(item.title, actions.map { SettingRow(labelsContext.getString(it)) }, 0, ::back) { choice ->
                when (val action = actions[choice]) {
                    R.string.queue_up, R.string.queue_down -> {
                        val to = neighbours.first { it.second == action }.first
                        rows.put(shown[index], rows.getJSONObject(shown[to])).put(shown[to], row)
                        commit(to)
                    }
                    R.string.rename_category -> rename(item.title, ::back) {
                        row.put("label", it)
                        commit()
                    }
                    R.string.unpin_library -> {
                        rows.remove(shown[index])
                        commit(index.coerceAtMost(items.size - 2).coerceAtLeast(0))
                    }
                    else -> {
                        // A profile saved with every feed hidden shows them all, so store what is shown first.
                        if (stored.none { it.visible && it.key in homeSections && it.key != "later" }) {
                            entries.filterNot { it.value.library }.forEach { rows.getJSONObject(it.index).put("visible", true) }
                        }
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
