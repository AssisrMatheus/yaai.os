package os.yaai.tv

import android.app.Activity
import android.app.AlertDialog
import android.graphics.Bitmap
import android.graphics.BitmapFactory
import android.os.Handler
import android.os.Looper
import android.text.InputType
import android.view.Gravity
import android.view.KeyEvent
import android.view.SurfaceView
import android.view.View
import android.view.WindowManager
import android.view.inputmethod.EditorInfo
import android.widget.EditText
import android.widget.FrameLayout
import android.widget.LinearLayout
import android.widget.ScrollView
import android.widget.TextView
import android.widget.Toast
import java.util.concurrent.Executors
import java.util.concurrent.TimeUnit
import okhttp3.OkHttpClient
import okhttp3.Request
import org.json.JSONObject

// screen: docs/screens/live-tv.screen.md
// spec: docs/specs/live-tv.spec.md#guide
/** Only native handles and the latest presentation live on the activity thread. */
@androidx.annotation.OptIn(androidx.media3.common.util.UnstableApi::class)
internal class LiveTv(
    private val host: Activity,
    private val scale: () -> Float,
    private val glass: () -> Boolean,
    private val motion: () -> Boolean,
    private val focusTv: (Boolean) -> Unit,
    private val interrupt: () -> Unit,
) {
    private external fun dispatch(path: String, event: String, now: Long): String
    private val worker = Executors.newSingleThreadExecutor()
    private val art = Executors.newFixedThreadPool(2)
    private val main = Handler(Looper.getMainLooper())
    private val root get() = host.findViewById<FrameLayout>(R.id.home_root)
    private var viewer = 0L
    private var generation = 0L
    private var active = false
    private var guide: LiveGuide? = null
    private var playback: LivePlayback? = null
    // screen: docs/screens/tv-screensaver.screen.md#lifecycle
    val idleMedia get() = playback?.idleMedia
    private var prompt: AlertDialog? = null
    private var reminder: AlertDialog? = null
    private var navbar = false
    private var restore = false
    private var previewPending = false
    private val preview = Runnable {
        previewPending = false
        if (active && motion() && guide != null && playback == null && !navbar) send("preview")
    }
    private val clock = object : Runnable {
        override fun run() {
            if (!active) return
            send("tick")
            playback?.progress()
            main.postDelayed(this, 1000)
        }
    }

    fun profile(id: Long) {
        if (viewer == id) return
        exit()
        viewer = id
        send("profile")
    }

    fun resume() {
        active = true
        if (restore) { restore = false; open() }
        else if (homeGroups != null) send("home")
        main.removeCallbacks(clock)
        main.post(clock)
    }

    fun pause() {
        active = false
        main.removeCallbacks(clock)
        restore = guide != null || playback != null
        exit()
    }

    fun destroy() {
        worker.shutdownNow()
        art.shutdownNow()
        main.removeCallbacksAndMessages(null)
    }

    private val navigation get() = host.findViewById<NavigationBar>(R.id.navigation)
    private val lift = GuideScroll(host) { fraction ->
        navigation.translationY = -navigation.bottom * fraction
        guide?.let {
            it.translationY = (navigation.top - it.top) * fraction
            playback?.scroll(it)
        }
    }

    private fun scrollNavbar(show: Boolean) {
        navbar = show
        navigation.importantForAccessibility = if (show) View.IMPORTANT_FOR_ACCESSIBILITY_AUTO
            else View.IMPORTANT_FOR_ACCESSIBILITY_NO_HIDE_DESCENDANTS
        lift.move(if (show) 0f else 1f, motion())
    }

    fun preferences() {
        guide?.preferences(scale(), glass(), motion())
    }

    // screen: docs/screens/tv-home.screen.md#for-you
    private var homeGroups: ((List<HomeLiveCard>) -> Unit)? = null

    fun home(publish: (List<HomeLiveCard>) -> Unit) {
        homeGroups = publish
        if (active) send("home")
    }

    fun leaveHome() { homeGroups = null }

    // spec: docs/specs/live-tv.spec.md#guide
    private var lookup = 0L

    fun search(query: String, done: (List<HomeLiveCard>, Boolean) -> Unit) {
        val ticket = ++lookup
        val profile = viewer
        fun read(action: String) {
            if (ticket != lookup || viewer != profile || host.isDestroyed) return
            sourceCommand("$action:$query") { reply ->
                if (ticket != lookup) return@sourceCommand
                if (reply.optBoolean("pending")) {
                    // The TV clock drains the shared lineup job once a second.
                    main.postDelayed({ read("matches") }, 500)
                } else {
                    val rows = reply.optJSONArray("stations")
                    val shelf = Shelf("tv:search", "")
                    val cards = List(rows?.length() ?: 0) { index ->
                        val row = requireNotNull(rows).getJSONObject(index)
                        HomeLiveCard(shelf, row.getString("id"), row, true)
                    }
                    done(cards, reply.optBoolean("failed"))
                }
            }
        }
        read("lookup")
    }

    fun tune(group: String, id: String) {
        send("station:" + org.json.JSONArray().put(group).put(id))
    }

    fun open() {
        navbar = false
        guide?.requestFocus()
        show("open")
    }

    private fun show(mode: String) {
        if (mode == "expand") {
            navbar = false
            focusTv(false)
            closeGuide()
            return
        }
        if (guide == null) {
            guide = LiveGuide(host) { event ->
                if (navbar) { scrollNavbar(false); focusTv(false) }
                send(event)
            }.also {
                it.preferences(scale(), glass(), motion())
                it.loadLogo = ::logo
                it.isClickable = true
                it.isFocusableInTouchMode = true
                if (mode == "open") {
                    it.onScroll = { view -> playback?.scroll(view) }
                    it.addOnLayoutChangeListener { v, _, _, _, _, _, _, _, _ ->
                        if (guide === v) {
                            lift.sync()
                            playback?.dock(v as LiveGuide, v.blocked)
                        }
                    }
                    host.findViewById<View>(R.id.browse_content).visibility = View.GONE
                    val content = host.findViewById<LinearLayout>(R.id.home_content)
                    content.addView(it, LinearLayout.LayoutParams(-1, content.height - content.paddingTop).apply {
                        topMargin = (12 * host.resources.displayMetrics.density).toInt()
                    })
                } else root.addView(it, -1, -1)
                it.requestFocus()
            }
        }
        if (mode != "open") playback?.layout(mode) else {
            scrollNavbar(false)
            guide?.let { playback?.dock(it, false) }
        }
        send(mode)
    }

    private fun closeGuide() {
        main.removeCallbacks(preview)
        previewPending = false
        guide?.let { (it.parent as? android.view.ViewGroup)?.removeView(it) }
        host.findViewById<View>(R.id.browse_content).visibility = View.VISIBLE
        guide = null
        lift.move(0f, false)
        navigation.importantForAccessibility = View.IMPORTANT_FOR_ACCESSIBILITY_AUTO
        host.findViewById<NavigationBar>(R.id.navigation).apply {
            for (i in 0 until childCount) getChildAt(i).isEnabled = true
        }
        playback?.layout("")
    }

    private fun stop() {
        playback?.release()
        playback = null
        send("stop")
    }

    fun exit() {
        if (sourceResult != null) send("source-cancel")
        sourceResult = null
        generation++
        prompt?.dismiss()
        prompt = null
        reminder?.cancel()
        reminder = null
        closeGuide()
        stop()
        navbar = false
    }

    fun key(event: KeyEvent): Boolean {
        if (navbar) return false
        if (guide == null) return playback?.key(event) ?: false
        val action = when (event.keyCode) {
            KeyEvent.KEYCODE_MEDIA_PLAY_PAUSE -> "preview-toggle"
            19 -> "up"
            20 -> "down"
            21 -> "left"
            22 -> "right"
            23, 66 -> "ok"
            4 -> "back"
            else -> return true
        }
        if (event.action == KeyEvent.ACTION_DOWN && (event.repeatCount == 0 || event.keyCode in 19..22)) send(action)
        return true
    }

    private fun send(event: String) {
        val id = viewer
        if (id == 0L || worker.isShutdown) return
        if (event == "preview-toggle") {
            guide?.takeUnless { it.blocked }?.let { playback?.togglePreview(it) }
            return
        }
        if (event == "failed-playback") {
            guide?.previewControl(null)
            guide?.resetPicture()
        }
        val ticket = generation
        val home = homeGroups
        worker.execute {
            val file = host.noBackupFilesDir.resolve("tv-$id.json")
            val data = dispatch(file.absolutePath, event, System.currentTimeMillis() / 1000)
            if (data != "null") {
                val reply = JSONObject(data)
                val stations = reply.optJSONArray("groups")?.let(::stationCards)
                main.post {
                    if (!active || host.isDestroyed || id != viewer || ticket != generation) return@post
                    if (home === homeGroups && stations != null) home?.invoke(stations)
                    if (event.startsWith("station:") && home !== homeGroups) {
                        send("stop")
                        return@post
                    }
                    if (event != "home") apply(reply)
                }
            }
        }
    }

    // screen: docs/screens/tv-settings.screen.md#behaviours
    private var sourceResult: ((String) -> Unit)? = null

    fun sourceInfo(done: (JSONObject) -> Unit) = sourceCommand("source-info", done)

    private fun sourceCommand(event: String, done: (JSONObject) -> Unit) {
        val id = viewer
        if (id == 0L) return done(JSONObject())
        worker.execute {
            val file = host.noBackupFilesDir.resolve("tv-$id.json")
            val reply = JSONObject(dispatch(file.absolutePath, event, System.currentTimeMillis() / 1000))
            main.post { if (id == viewer && !host.isDestroyed) done(reply) }
        }
    }

    fun manageSource(action: Int, customGuide: Boolean, changed: () -> Unit) {
        if (action == R.string.source_delete) {
            sourceCommand("source-delete") { reply ->
                if (reply.optString("effect") == "deleted") {
                    stop()
                    reminder?.dismiss()
                    reminder = null
                    homeGroups?.invoke(emptyList())
                    changed()
                } else notice(R.string.live_storage)
            }
        } else form(false, action = action, customGuide = customGuide, changed = changed)
    }

    private fun notice(id: Int) = Toast.makeText(host, id, Toast.LENGTH_SHORT).show()

    private fun apply(reply: JSONObject) {
        val model = reply.optJSONObject("model")
        val effect = reply.optString("effect")
        if (sourceResult != null && effect in listOf("invalid", "denied", "failed", "storage", "replaced")) {
            val finish = sourceResult
            sourceResult = null
            finish?.invoke(effect)
            if (effect != "replaced") return
        }
        if (effect == "replaced") {
            prompt?.dismiss()
            val reopen = playback != null && guide == null
            playback?.release()
            playback = null
            guide?.previewControl(null)
            reminder?.dismiss()
            reminder = null
            if (reopen) open()
            if (homeGroups != null) send("home")
        }
        if (model != null) guide?.let { view ->
            view.hasPicture = playback?.showing == true || effect == "preview"
            view.render(model, navbar)
            host.findViewById<NavigationBar>(R.id.navigation).apply {
                for (i in 0 until childCount) getChildAt(i).isEnabled = !view.blocked
            }
            if (!model.optBoolean("simple") && !model.optBoolean("compact")) {
                val blocked = model.getJSONArray("menu").length() > 0
                playback?.dock(view, blocked)
                if (!blocked && !navbar && motion() && playback == null && !previewPending && effect != "preview" &&
                    !model.optBoolean("vod") && model.optInt("total") > 0) {
                    previewPending = true
                    main.postDelayed(preview, 700)
                }
            }
        }
        if (reply.has("programme")) playback?.programme(reply.optJSONObject("programme"))
        when (reply.optString("effect")) {
            "setup" -> form(false)
            "initial" -> form(false, true)
            "search" -> form(true)
            "create_group", "rename_group", "delete_group", "group_invalid" ->
                if (model != null && guide != null) groupForm(model, effect == "group_invalid")
            "exit", "navbar" -> toNavbar()
            "close" -> closeGuide()
            "reminder" -> notifyViewer(reply.getJSONObject("reminder"))
            "preview", "tune" -> {
                val previewing = effect == "preview"
                if (previewing && (guide == null || playback != null)) return
                if (!previewing) {
                    navbar = false
                    interrupt()
                    prompt?.dismiss()
                    closeGuide()
                }
                if (playback?.matches(reply) != true) {
                    playback?.release()
                    playback = LivePlayback(host, root, viewer, ::show, {
                        if (playback?.broadcast != true) stop()
                        show("open")
                    }, reply, ::send, scale = scale(), motion = motion(), glass = glass())
                }
                if (previewing) guide?.let { playback?.dock(it, false) }
            }
            "loading" -> if (guide != null && model?.optInt("total") != 0) notice(R.string.live_loading)
            "listings" -> if (guide != null) notice(R.string.live_listings)
            "storage" -> notice(R.string.live_storage)
            "denied", "invalid", "movies", "expired", "failed" -> if (guide != null || !reply.has("model")) {
                val error = reply.optString("effect")
                val text = if (error == "expired" || error == "denied") R.string.live_expired else R.string.live_failed
                prompt = AlertDialog.Builder(host).setMessage(text)
                    .setPositiveButton(R.string.retry) { _, _ -> when (error) {
                        "movies" -> send("retry-vod")
                        "invalid", "denied" -> form(false)
                        else -> send("refresh")
                    } }
                    .setNeutralButton(R.string.live_setup) { _, _ -> form(false) }
                    .setNegativeButton(R.string.cancel, null).show()
            }
        }
    }

    private fun groupForm(model: JSONObject, invalid: Boolean) {
        val action = model.getString("groupAction")
        val name = model.getString("groupName")
        val command = "group:" + model.getString("groupToken") + ":"
        val builder = AlertDialog.Builder(host)
            .setOnCancelListener { send("group_cancel") }
            .setNegativeButton(R.string.cancel) { dialog, _ -> dialog.cancel() }
        if (action == "delete_group") {
            prompt = builder.setTitle(host.getString(R.string.live_confirm_group, name))
                .setMessage(R.string.live_keep_channels)
                .setPositiveButton(R.string.live_delete_group) { _, _ -> send(command + "confirm") }
                .show().also { it.getButton(AlertDialog.BUTTON_NEGATIVE).requestFocus() }
            return
        }
        val field = EditText(host).apply {
            setHint(R.string.live_group_name)
            setSingleLine()
            imeOptions = EditorInfo.IME_ACTION_DONE or EditorInfo.IME_FLAG_NO_PERSONALIZED_LEARNING
            setText(name)
            selectAll()
            if (invalid) error = host.getString(R.string.live_group_invalid)
        }
        val inset = (24 * host.resources.displayMetrics.density).toInt()
        val dialog = builder.setTitle(if (action == "create_group") R.string.live_create_group else R.string.live_rename_group)
            .setView(FrameLayout(host).apply { setPadding(inset, inset, inset, 0); addView(field, -1, -2) })
            .setPositiveButton(R.string.save, null).show()
        prompt = dialog
        val save = dialog.getButton(AlertDialog.BUTTON_POSITIVE)
        save.setOnClickListener {
            val draft = field.text.toString()
            if (listOf(R.string.live_live, R.string.live_favourites, R.string.live_vod)
                    .any { host.getString(it).equals(draft.trim(), ignoreCase = true) }) {
                field.error = host.getString(R.string.live_group_invalid)
                field.requestFocus()
            } else if (dialog.isShowing) {
                dialog.dismiss()
                send(command + draft)
            }
        }
        field.setOnEditorActionListener { _, id, _ -> id == EditorInfo.IME_ACTION_DONE && save.performClick() }
        field.requestFocus()
    }

    private fun toNavbar() {
        scrollNavbar(true)
        guide?.yieldFocus()
        focusTv(true)
    }

    private fun notifyViewer(item: JSONObject) {
        reminder = AlertDialog.Builder(host).setTitle(item.getString("title"))
            .setMessage(item.getString("channel"))
            .setPositiveButton(R.string.live_watch) { _, _ -> send("accept") }
            .setNegativeButton(R.string.cancel) { _, _ -> send("dismiss") }
            .setOnCancelListener { send("dismiss") }.show().also { sheet ->
                val remaining = item.getLong("end") * 1000 - System.currentTimeMillis()
                main.postDelayed({ if (sheet.isShowing) sheet.cancel() }, remaining.coerceIn(1L, 60000L))
            }
    }

    private fun form(search: Boolean, initial: Boolean = false, action: Int = R.string.live_setup,
                     customGuide: Boolean = false, changed: (() -> Unit)? = null) {
        val edit = action == R.string.source_edit
        val box = LinearLayout(host).apply { orientation = LinearLayout.VERTICAL }
        val pad = (24 * host.resources.displayMetrics.density).toInt()
        box.setPadding(pad, 0, pad, 0)
        fun field(label: Int, secret: Boolean = false) = EditText(host).apply {
            setHint(label)
            setSingleLine()
            inputType = InputType.TYPE_CLASS_TEXT or if (secret) InputType.TYPE_TEXT_VARIATION_PASSWORD
                else InputType.TYPE_TEXT_FLAG_NO_SUGGESTIONS
            imeOptions = EditorInfo.IME_FLAG_NO_PERSONALIZED_LEARNING or EditorInfo.IME_ACTION_NEXT
            importantForAutofill = View.IMPORTANT_FOR_AUTOFILL_NO
            isSaveEnabled = false
            box.addView(this, -1, -2)
        }
        val label = if (search) R.string.live_search else action
        if (edit) box.addView(TextView(host).apply { setText(R.string.source_keep) })
        if (edit || action == R.string.source_replace) box.addView(TextView(host).apply { setText(R.string.source_change) })
        val value = field(if (search) label else R.string.live_address)
        val credentials = if (search) emptyList() else listOf(
            field(R.string.live_user), field(R.string.live_password, true), field(R.string.live_epg)
        )
        val clearGuide = if (edit && customGuide) android.widget.CheckBox(host).apply {
            setText(R.string.source_clear)
            setOnCheckedChangeListener { _, checked -> credentials.last().isEnabled = !checked }
            box.addView(this)
        } else null
        if (!search) box.addView(TextView(host).apply { setText(R.string.live_warning) })
        val last = credentials.lastOrNull() ?: value
        last.imeOptions = EditorInfo.IME_FLAG_NO_PERSONALIZED_LEARNING or EditorInfo.IME_ACTION_DONE
        val sheet = AlertDialog.Builder(host).apply { if (!search) setTitle(label) }
            .setView(ScrollView(host).apply { addView(box) })
            .setNegativeButton(R.string.cancel) { dialog, _ -> dialog.cancel() }
            .setOnCancelListener {
                if (sourceResult != null) {
                    sourceResult = null
                    send("source-cancel")
                }
                if (initial) toNavbar()
            }
            .setPositiveButton(if (search) label else if (edit) R.string.save else R.string.live_connect, null).create()
        if (!search) sheet.window?.addFlags(WindowManager.LayoutParams.FLAG_SECURE)
        sheet.show()
        prompt = sheet
        val confirm = sheet.getButton(AlertDialog.BUTTON_POSITIVE)
        confirm.setOnClickListener {
            val text = value.text.toString().trim()
            if (search) send("query:$text")
            else {
                if (!edit && text.isBlank()) {
                    value.error = host.getString(R.string.live_address)
                    value.requestFocus()
                    return@setOnClickListener
                }
                val source = JSONObject().put("url", text).put("username", credentials[0].text.toString().trim())
                    .put("password", credentials[1].text.toString()).put("epg", credentials[2].text.toString().trim())
                val operation = when {
                    clearGuide?.isChecked == true -> "clear-guide"
                    edit -> "edit-source"
                    else -> "source"
                }
                if (changed != null) {
                    if (sourceResult != null) return@setOnClickListener
                    confirm.isEnabled = false
                    sheet.setTitle(R.string.live_loading)
                    sourceResult = { effect ->
                        if (effect == "replaced") {
                            sheet.dismiss()
                            changed()
                        } else {
                            confirm.isEnabled = true
                            sheet.setTitle(when (effect) {
                                "storage" -> R.string.live_storage
                                "denied" -> R.string.live_expired
                                else -> R.string.live_failed
                            })
                            value.requestFocus()
                        }
                    }
                }
                send("$operation:$source")
                if (changed != null) return@setOnClickListener
            }
            sheet.dismiss()
        }
        last.setOnEditorActionListener { _, action, _ ->
            action == EditorInfo.IME_ACTION_DONE && confirm.performClick()
        }
        value.requestFocus()
    }

    private val client by lazy { OkHttpClient.Builder().callTimeout(6, TimeUnit.SECONDS).followRedirects(false).build() }

    fun logo(url: String, publish: (Bitmap?) -> Unit) {
        art.execute {
            val bitmap = try {
                val request = Request.Builder().url(url).build()
                if (!iptvTarget(request.url, request.url)) null else client.newCall(request).execute().use { result ->
                    val body = result.body ?: return@use null
                    if (!result.isSuccessful || body.contentLength() > 512 * 1024) return@use null
                    val bytes = result.peekBody(512 * 1024L).bytes()
                    val bounds = BitmapFactory.Options().apply { inJustDecodeBounds = true }
                    BitmapFactory.decodeByteArray(bytes, 0, bytes.size, bounds)
                    if (bounds.outWidth !in 1..4096 || bounds.outHeight !in 1..4096) return@use null
                    bounds.inJustDecodeBounds = false
                    bounds.inSampleSize = (maxOf(bounds.outWidth, bounds.outHeight) / 128).coerceAtLeast(1)
                    BitmapFactory.decodeByteArray(bytes, 0, bytes.size, bounds)
                }
            } catch (_: java.io.IOException) { null } catch (_: IllegalArgumentException) { null }
            main.post { if (!host.isDestroyed) publish(bitmap) }
        }
    }
}
