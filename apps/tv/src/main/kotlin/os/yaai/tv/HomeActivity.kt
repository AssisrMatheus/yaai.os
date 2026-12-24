package os.yaai.tv

import android.app.Activity
import androidx.media3.common.C
import android.view.View
import android.view.ViewGroup
import android.os.SystemClock
import android.media.AudioManager
import android.content.BroadcastReceiver
import android.content.ComponentName
import android.content.Context
import android.content.Intent
import android.content.IntentFilter
import android.graphics.drawable.Drawable
import android.os.Bundle
import android.os.UserManager
import android.provider.Settings
import android.view.KeyEvent
import android.widget.Button
import android.widget.GridLayout
import android.widget.EditText
import android.view.inputmethod.EditorInfo
import android.widget.TextView
import java.util.concurrent.CompletableFuture
import java.util.concurrent.Executors
import java.util.concurrent.LinkedBlockingQueue
import android.app.AlertDialog
import android.content.pm.ApplicationInfo
import java.io.File
import org.json.JSONObject

// Native surface and lifecycle bridge. Rust owns the selection and command decisions.
// screen: docs/screens/tv-home.screen.md
@androidx.annotation.OptIn(androidx.media3.common.util.UnstableApi::class)
class HomeActivity : Activity() {
    private external fun input(current: Int, active: Int, count: Int, columns: Int, key: Int, index: Int, restored: Int): Long

    private data class Tile(val component: ComponentName, val label: String, val icon: Drawable)
    private val worker = Executors.newSingleThreadExecutor()
    @Volatile private var request = 0L
    private var tiles = emptyList<Tile>()
    private lateinit var controls: List<Button>
    private lateinit var status: TextView
    private val tabs = 9
    private lateinit var updates: TvUpdate
    private lateinit var youtubePhone: YouTubePhoneSetup
    private fun tabFor(route: Int) = if (route == 0 && catalog != null) 3 else when (route) {
        1 -> 4
        2 -> 3
        3 -> 0
        5 -> 7
        6 -> 6
        7 -> 5
        else -> 2
    }
    private val activeTab get() = tabFor(active)
    private val regularSidebar by lazy { CollectionSidebar(findViewById(R.id.collection_pane)) }
    private val mergedSidebar by lazy { CollectionSidebar(findViewById(R.id.catalog_pane)) }
    private val sidebar get() = if (catalog == null) regularSidebar else mergedSidebar
    private var libraryArt = LibraryArt.STILL
    private val columns: Int get() {
        val density = preferences?.optInt("columns", 5) ?: 5
        if (active == 5) return density
        val standard = mediaColumns(density, sidebar.visible)
        return if (active == 2) libraryArt.columns(standard) else standard
    }
    private val waiting by lazy { findViewById<LoadingScene>(R.id.initial_load) }

    private fun loading(kind: LoadingScene.Layout) {
        waiting.translationY = if (kind == LoadingScene.Layout.HOME || kind == LoadingScene.Layout.POSTERS) 0f else 46 * resources.displayMetrics.density
        if (active == 1) {
            val grid = findViewById<GridLayout>(R.id.grid)
            val viewport = grid.parent as View
            val ticket = request
            waiting.viewTreeObserver.addOnPreDrawListener(object : android.view.ViewTreeObserver.OnPreDrawListener {
                override fun onPreDraw(): Boolean {
                    waiting.viewTreeObserver.removeOnPreDrawListener(this)
                    if (request == ticket && waiting.isShown) {
                        val location = IntArray(2)
                        viewport.getLocationInWindow(location)
                        waiting.translationY = (location[1] - waiting.top).toFloat()
                    }
                    return true
                }
            })
        }
        waiting.show(kind, if (kind == LoadingScene.Layout.POSTERS) LibraryArt.POSTER.columns(columns) else columns, scale, sidebar.width)
    }

    private fun loaded() {
        waiting.visibility = View.GONE
        status.alpha = 1f
    }
    private val motion get() = preferences?.optBoolean("reduced_motion") != true

    // screen: docs/screens/tv-home.screen.md#library
    private fun resizeCollection(expand: Boolean) {
        if (!sidebar.available || sidebar.visible == expand) return
        val grid = findViewById<GridLayout>(R.id.grid)
        val before = sidebar.width
        if (expand) sidebar.reveal() else sidebar.collapse()
        if (catalog != null) {
            findViewById<HomeBackdrop>(R.id.backdrop).reserve(sidebar.width)
            if (active == 0) (findViewById<View>(R.id.feature_art).parent as View).visibility = if (expand) View.GONE else View.VISIBLE
        }
        val grouped = shelves.enabled
        shelves.detach()
        grid.removeAllViews()
        grid.columnCount = columns
        if (videoWindow != null) remountVideos(grid) else {
            if (setup.view.visibility != View.VISIBLE) controls.drop(tabs).forEach { addCard(grid, it, !grouped) }
            if (grouped) mountShelves()
        }
        // Row alignment can cancel the grid animator while the sidebar is sliding.
        val viewport = grid.parent as View
        viewport.animate().cancel()
        viewport.translationX = if (motion) viewport.translationX + before - sidebar.width else 0f
        if (motion) viewport.animate().translationX(0f)
            .setDuration(resources.getInteger(R.integer.collection_slide).toLong()).setInterpolator(browseEase).start()
    }

    private fun enterSidebar() {
        if (managingHistory) {
            managingHistory = false
            status.text = message(R.string.yt_history)
        }
        waitingRight = null
        enterResults = false
        resizeCollection(true)
        cancelPress()
        if (sidebar.enter()) controlAt(selected)?.isSelected = false
    }

    private fun leaveSidebar(content: Boolean) {
        cancelCategoryPreview()
        if (active == 1 && !content) cancelFeedPreview()
        val target = if (content && controlCount > tabs) selected.takeIf { it in tabs until controlCount } ?: (tabs + shelves.lead) else activeTab
        if (target >= tabs) send(-4, target)
        if (target < tabs) {
            controlAt(selected)?.isSelected = false
            selected = activeTab
        }
        selectedButton.isSelected = true
        selectedButton.requestFocusFromTouch()
    }

    private fun sidebarKey(event: KeyEvent): Boolean {
        if (!sidebar.available) return false
        val key = event.keyCode
        if (!sidebar.focused) {
            if ((active == 1 || catalog != null && catalog?.path.isNullOrEmpty()) && selected >= tabs && key == KeyEvent.KEYCODE_BACK) {
                if (event.action == KeyEvent.ACTION_DOWN && event.repeatCount == 0) enterSidebar()
                return true
            }
            if (event.action != KeyEvent.ACTION_DOWN || key != KeyEvent.KEYCODE_DPAD_LEFT ||
                selected < tabs || !(if (shelves.enabled) shelves.leading(selected - tabs) else (selected - tabs) % findViewById<GridLayout>(R.id.grid).columnCount == 0)) return false
            enterSidebar()
            return true
        }
        if (event.action != KeyEvent.ACTION_DOWN) return true
        when (key) {
            KeyEvent.KEYCODE_DPAD_UP -> if (!sidebar.move(-1)) leaveSidebar(false)
            KeyEvent.KEYCODE_DPAD_DOWN -> sidebar.move(1)
            KeyEvent.KEYCODE_DPAD_RIGHT -> if (active == 3) leaveSidebar(true) else if (event.repeatCount == 0) sidebar.activate()
            KeyEvent.KEYCODE_BACK -> if (event.repeatCount == 0) {
                if (catalog != null || active == 1 || active == 2 && provider.isEmpty()) returnHome() else send(key)
            }
            KeyEvent.KEYCODE_DPAD_CENTER, KeyEvent.KEYCODE_ENTER -> if (event.repeatCount == 0) sidebar.activate()
            KeyEvent.KEYCODE_DPAD_LEFT -> Unit
            else -> return false
        }
        return true
    }
    private val combined get() = catalog != null || active == 0 || active == 3
    private var selected = 2

    override fun attachBaseContext(base: android.content.Context) {
        super.attachBaseContext(tvContext(base))
    }

    // screen: docs/screens/tv-home.screen.md#lifecycle
    private var unlockReceiver: BroadcastReceiver? = null

    private fun waitForUnlock(users: UserManager) {
        setContentView(android.widget.ImageView(this).apply {
            setBackgroundColor(getColor(R.color.background))
            setImageResource(R.drawable.mark)
            scaleType = android.widget.ImageView.ScaleType.CENTER
        })
        var restarting = false
        fun startWhenReady() {
            if (restarting || isDestroyed || isFinishing || !users.isUserUnlocked) return
            restarting = true
            recreate()
        }
        val receiver = object : BroadcastReceiver() {
            override fun onReceive(context: Context, intent: Intent) {
                startWhenReady()
            }
        }
        unlockReceiver = receiver
        registerReceiver(receiver, IntentFilter(Intent.ACTION_USER_UNLOCKED))
        // Unlock can race the first check and receiver registration.
        startWhenReady()
    }

    override fun onCreate(state: Bundle?) {
        super.onCreate(state)
        val users = getSystemService(USER_SERVICE) as UserManager
        if (!users.isUserUnlocked) return waitForUnlock(users)
        System.loadLibrary("yaai_tv")
        setContentView(R.layout.home)
        orbit.requestedMotion = ::backdropMotion
        saver.onVisibilityChanged = {
            refreshBackdrops()
            if (!saver.visible && saverEntry == SaverEntry.RESTORE) {
                saverEntry = SaverEntry.HOME
                if (saver.focused) finishSaverRecovery()
            }
        }
        updates = TvUpdate(this)
        youtubePhone = YouTubePhoneSetup(this)
        controls = listOf(R.id.find, R.id.queue, R.id.feed, R.id.library, R.id.youtube, R.id.streams, R.id.live_tv, R.id.apps, R.id.settings)
            .map { findViewById<Button>(it) }
        controls.forEachIndexed { index, button ->
            button.isActivated = index == activeTab
            button.setOnClickListener { send(-1, index) }
            // screen: docs/screens/tv-home.screen.md#view
            if (button.id == R.id.settings) button.setOnLongClickListener {
                openSystem(Intent(Settings.ACTION_SETTINGS))
                true
            }
            // BP-NAV-015: every arrival of focus on a tab is an intent, including Back to the navbar.
            // Search, Queue and Settings keep the navigation bar's own hint listener.
            if (index in 2..5) button.setOnFocusChangeListener { view, focused -> if (focused) view.post { prefetchTabs() } }
        }
        featureActions = findViewById(R.id.feature_actions)
        for (id in listOf(R.id.feature_start, R.id.feature_more)) {
            findViewById<Button>(id).apply {
                setOnFocusChangeListener { view, focused -> view.isSelected = focused }
                setOnClickListener {
                    if (active != 0 || libraryBusy || featuredCard() == null) return@setOnClickListener
                    if (selected < tabs) send(KeyEvent.KEYCODE_DPAD_DOWN)
                    if (selected < tabs) return@setOnClickListener
                    if (id == R.id.feature_start) send(KeyEvent.KEYCODE_DPAD_CENTER) else inspectCard(full = true)
                }
            }
        }
        status = findViewById(R.id.status)
        status.addTextChangedListener(object : android.text.TextWatcher {
            override fun beforeTextChanged(s: CharSequence?, start: Int, count: Int, after: Int) = Unit
            override fun onTextChanged(s: CharSequence?, start: Int, before: Int, count: Int) = Unit
            override fun afterTextChanged(s: android.text.Editable?) {
                status.visibility = if (s.isNullOrEmpty()) View.GONE else View.VISIBLE
            }
        })
        val grid = findViewById<GridLayout>(R.id.grid)
        val scroll = grid.parent as android.widget.ScrollView
        val bottom = grid.paddingBottom
        scroll.addOnLayoutChangeListener { _, _, _, _, _, _, _, _, _ ->
            val first = grid.getChildAt(0)
            val reserve = if ((active == 0 || active == 2) && first != null && first.height > 0) {
                val margins = first.layoutParams as GridLayout.LayoutParams
                scroll.height - first.height - margins.topMargin - margins.bottomMargin
            } else 0
            val padding = maxOf(bottom, reserve)
            if (padding != grid.paddingBottom) grid.setPadding(0, 0, 0, padding)
            if (active == 0 && !scroll.isInTouchMode) alignHomeRow(grid)
            if (active == 2 && !scroll.isInTouchMode) alignLibrary()
        }
        scroll.setOnScrollChangeListener { _, _, y, _, old ->
            if (grid.childCount == 0 || active == 5) return@setOnScrollChangeListener
            if (shelves.enabled) {
                if (scroll.isInTouchMode) shelves.visibleRow(y, old, scroll.height)?.let(::browseViewport)
                return@setOnScrollChangeListener
            }
            val row = grid.getChildAt(0).layoutParams as GridLayout.LayoutParams
            val pitch = videoWindow?.pitch ?: row.height + row.topMargin + row.bottomMargin
            if (pitch <= 0) return@setOnScrollChangeListener
            val center = scroll.height / 2
            if ((old + center) / pitch != (y + center) / pitch) {
                val anchor = (y + center) / pitch * grid.columnCount
                if (active == 0 && scroll.isInTouchMode && y > old) attachHomeBatch(grid, anchor)
                // Remote navigation already moved the window in send(). A second, centred
                // window would evict its entering row during the scroll animation.
                if (videoWindow == null || scroll.isInTouchMode) loadNearby(anchor)
                if (scroll.isInTouchMode) pageNear(anchor)
            }
        }
        send(-3)
        if (saver.interrupted(intent.hasCategory(Intent.CATEGORY_HOME))) saverEntry = SaverEntry.RESTORE
        else enterHome()
    }

    // screen: docs/screens/tv-screensaver.screen.md#lifecycle
    // The profile picker owns a separate window. Wait until wake to open it after a Home restart.
    private enum class SaverEntry { NONE, RESTORE, HOME }
    private var saverEntry = SaverEntry.NONE

    private fun focusSaver(focused: Boolean) {
        saver.focus(focused)
        if (!focused) return
        when (saverEntry) {
            SaverEntry.RESTORE -> if (!saver.visible) saver.preview()
            SaverEntry.HOME -> finishSaverRecovery()
            SaverEntry.NONE -> Unit
        }
    }

    private fun finishSaverRecovery() {
        saverEntry = SaverEntry.NONE
        enterHome()
    }

    override fun onNewIntent(intent: Intent) {
        super.onNewIntent(intent)
        if (unlockReceiver != null) return
        // Android can deliver the same Home launch twice before granting window focus.
        if (saverEntry == SaverEntry.RESTORE && !saver.visible && intent.hasCategory(Intent.CATEGORY_HOME)) return
        saverEntry = SaverEntry.NONE
        saver.reset()
        updates.dismiss()
        youtubePhone.dismiss()
        twitchAccount.cancel()
        settings.close()
        cancelQueue()
        clearChannelPages()
        closeVideo()
        dialog?.dismiss()
        pairing = null
        libraryBusy = false
        resetGrid()
        active = 0
        request++
        send(-3)
        enterHome()
    }

    // screen: docs/screens/tv-settings.screen.md#device-controls
    private val remote = LanRemote(this)

    override fun onActivityResult(requestCode: Int, resultCode: Int, data: Intent?) {
        super.onActivityResult(requestCode, resultCode, data)
        if (requestCode == LanRemote.PICK_APK && resultCode == RESULT_OK) remote.install(data)
    }

    override fun onResume() {
        super.onResume()
        if (unlockReceiver != null) return
        SleepTimer.resume(this)
        remote.resume()
        updates.check()
        settings.detectProjector()
        starts.resume()
        if (playbackChannel != null && videoLayer == null) returnToChannel()
        else if (videoWindow != null && channelPage == null && pictured.isEmpty()) loadNearby()
        focusSaver(hasWindowFocus())
        liveTv.resume()
        if (active == 5) discover()
        if (active == 7 && streamPage.checkingReturns) checkReturns()
        homeLive?.let { checkHomeReturns(it) }
    }

    // screen: docs/screens/tv-home.screen.md#lifecycle
    override fun onPause() {
        if (unlockReceiver != null) return super.onPause()
        settings.cancelCalibration()
        saver.focus(false)
        updates.dismiss()
        youtubePhone.dismiss()
        remote.pause()
        historyPrompt?.dismiss()
        starts.pause()
        liveTv.pause()
        if (changing.visibility == View.VISIBLE) stopChange()
        cancelQueue()
        closeVideo()
        recordingBuffers.clear()
        status.removeCallbacks(prepareFocused)
        HeadStart.clear()
        preparedRecording = null
        super.onPause()
    }

    override fun onTrimMemory(level: Int) {
        super.onTrimMemory(level)
        recordingBuffers.clear()
    }

    override fun onStop() {
        if (unlockReceiver != null) return super.onStop()
        updates.dismiss()
        youtubePhone.dismiss()
        settings.close()
        discussion.close()
        super.onStop()
    }

    override fun onDestroy() {
        unlockReceiver?.let {
            unregisterReceiver(it)
            return super.onDestroy()
        }
        clearChannelPages()
        remote.close()
        updates.close()
        youtubePhone.close()
        cancelCategoryPreview()
        request++
        previewFeed?.let { status.removeCallbacks(it) }
        previewRevision++
        worker.shutdownNow()
        liveTv.destroy()
        streamPage.destroy()
        homeArt.destroy()
        twitchAccount.destroy()
        cancelBrowsing()
        actions.offer(Action(-1, 0, 0))
        accountWorker.shutdown()
        community.close()
        artwork.shutdownNow()
        textWorker.shutdownNow()
        resolver.shutdownNow()
        libraryThread.shutdownNow()
        super.onDestroy()
    }

    // Android can consume the first directional key just to leave touch mode.
    override fun onWindowFocusChanged(hasFocus: Boolean) {
        super.onWindowFocusChanged(hasFocus)
        if (unlockReceiver != null) return
        focusSaver(hasFocus && starts.resumed)
        if (hasFocus && ::controls.isInitialized) restoreRemote()
    }

    private fun restoreRemote() {
        if (settings.visible) settings.focus()
        else if (videoLayer != null) playerStrip?.resumeRemote()
        else if (finder.visible) finder.resume()
        else if (active == 7) return
        else if (!sidebar.focused) controlAt(selected)?.takeIf { it.isShown && it.isInTouchMode }?.requestFocusFromTouch()
    }

    override fun dispatchGenericMotionEvent(event: android.view.MotionEvent): Boolean {
        if (unlockReceiver != null) return super.dispatchGenericMotionEvent(event)
        if (event.actionMasked == android.view.MotionEvent.ACTION_HOVER_MOVE ||
            event.actionMasked == android.view.MotionEvent.ACTION_SCROLL) {
            if (saver.pointer()) return true
        }
        return super.dispatchGenericMotionEvent(event)
    }

    override fun dispatchTouchEvent(event: android.view.MotionEvent): Boolean {
        if (unlockReceiver != null) return super.dispatchTouchEvent(event)
        if (saver.touch(event)) return true
        if (event.actionMasked == android.view.MotionEvent.ACTION_MOVE && active == 0 && videoLayer == null) rail.clear()
        val handled = super.dispatchTouchEvent(event)
        if (event.actionMasked == android.view.MotionEvent.ACTION_UP) {
            status.post { if (hasWindowFocus() && !isDestroyed) restoreRemote() }
        }
        return handled
    }

    override fun dispatchKeyEvent(event: KeyEvent): Boolean {
        if (unlockReceiver != null) return super.dispatchKeyEvent(event)
        if (saver.key(event)) return true
        if (!settings.visible && liveTv.key(event)) return true
        val key = event.keyCode
        if (settings.visible) {
            if (key == KeyEvent.KEYCODE_BACK || key == KeyEvent.KEYCODE_DPAD_LEFT) {
                if (event.action == KeyEvent.ACTION_DOWN && event.repeatCount == 0) settings.returnToParent()
                return true
            }
            if (settings.saving) return true
            return super.dispatchKeyEvent(event)
        }
        if (videoLayer != null) {
            if (stepping && key == KeyEvent.KEYCODE_BACK) {
                if (event.action == KeyEvent.ACTION_DOWN) closeVideo()
                return true
            }
            if (handleMediaKey(event)) return true
            if (discussion.chatFocused && key != KeyEvent.KEYCODE_BACK) {
                when (discussion.chatKey(event)) {
                    ChatRoute.NATIVE -> return super.dispatchKeyEvent(event)
                    ChatRoute.TRANSPORT -> if (event.action == KeyEvent.ACTION_DOWN) {
                        playerStrip?.yielded = false
                        reveal()
                        playerStrip?.restore()
                    }
                    else -> Unit
                }
                return true
            }
            if (key !in 19..23 && key != 4 && key != 66 && key != KeyEvent.KEYCODE_MENU) return super.dispatchKeyEvent(event)
            if (event.action == KeyEvent.ACTION_DOWN && (event.repeatCount == 0 || key in 21..22)) control(key)
            return true
        }
        if (changing.isShown) {
            if (event.action == KeyEvent.ACTION_DOWN && event.repeatCount == 0 &&
                (key == KeyEvent.KEYCODE_BACK || key == KeyEvent.KEYCODE_MEDIA_STOP ||
                    (cancelChange.isShown && (key == KeyEvent.KEYCODE_DPAD_CENTER || key == KeyEvent.KEYCODE_ENTER)))) {
                stopChange()
            }
            return true
        }
        if (queueBusy) {
            if (key == KeyEvent.KEYCODE_BACK && event.action == KeyEvent.ACTION_DOWN) {
                cancelQueue()
            }
            return true
        }
        if (updates.key(event)) return true
        // screen: docs/screens/tv-search.screen.md#input-and-accessibility
        if (finder.visible) {
            if (openingChannel != null && event.action == KeyEvent.ACTION_DOWN) {
                openingChannel = null
                if (key == KeyEvent.KEYCODE_BACK) return true
            }
            if (libraryBusy) {
                if (key == KeyEvent.KEYCODE_BACK && event.action == KeyEvent.ACTION_DOWN && event.repeatCount == 0) send(key)
                return true
            }
            return finder.key(event) ?: super.dispatchKeyEvent(event)
        }
        if (active == 7 && streamPage.key(event)) return true
        if (sidebarKey(event)) return true
        if (active == 0 && featureActions.isShown && handleFeatureKey(event)) return true
        if (key == KeyEvent.KEYCODE_DPAD_CENTER || key == KeyEvent.KEYCODE_ENTER) {
            // Let the focused cog distinguish a click from a hold and consume the release.
            if (currentFocus?.id == R.id.settings) return super.dispatchKeyEvent(event)
            val held = pressedCard
            if (event.action == KeyEvent.ACTION_UP && held != null) {
                cancelPress()
                if (!event.isCanceled && held === controlAt(selected)) send(key)
                return true
            }
            if (active != 5 && selected >= tabs && selectedButton.tag !is HomeAction && event.action == KeyEvent.ACTION_DOWN) {
                if (event.repeatCount == 0) {
                    cancelPress()
                    pressedCard = selectedButton
                    pressedCard?.isPressed = true
                    status.postDelayed(holdCard, android.view.ViewConfiguration.getLongPressTimeout().toLong())
                } else if (event.isLongPress) holdCard.run()
                return true
            }
        }
        if ((key == KeyEvent.KEYCODE_MENU || key == KeyEvent.KEYCODE_INFO) && active != 5 && selected >= tabs) {
            if (event.action == KeyEvent.ACTION_DOWN && event.repeatCount == 0) inspectCard()
            return true
        }
        if (key == KeyEvent.KEYCODE_SEARCH) {
            if (event.action == KeyEvent.ACTION_DOWN && event.repeatCount == 0) enterSearch()
            return true
        }
        if (key != KeyEvent.KEYCODE_BACK && key !in 19..23 && key != KeyEvent.KEYCODE_ENTER) {
            return super.dispatchKeyEvent(event)
        }
        if (event.action == KeyEvent.ACTION_DOWN && (event.repeatCount == 0 || key in 19..22)) {
            send(key, animateRows = motion && event.repeatCount == 0)
        }
        return true
    }

    private lateinit var featureActions: android.widget.LinearLayout

    // Keep the content index as the return anchor while focus is on either action.
    // screen: docs/screens/tv-home.screen.md#for-you
    private fun handleFeatureKey(event: KeyEvent): Boolean {
        val key = event.keyCode
        if (!featureActions.hasFocus()) {
            if (selected < tabs || key != KeyEvent.KEYCODE_DPAD_UP || event.action != KeyEvent.ACTION_DOWN) return false
            cancelPress()
            if (findViewById<Button>(R.id.feature_start).requestFocus()) {
                selectedButton.isSelected = false
                return true
            }
            return false
        }
        if (key !in 19..23 && key != KeyEvent.KEYCODE_ENTER && key != KeyEvent.KEYCODE_BACK) return false
        if (event.action != KeyEvent.ACTION_DOWN || event.repeatCount != 0) return true
        page?.followHomeLead = false
        when (key) {
            KeyEvent.KEYCODE_DPAD_UP, KeyEvent.KEYCODE_BACK -> send(KeyEvent.KEYCODE_BACK)
            KeyEvent.KEYCODE_DPAD_DOWN -> send(-4, selected)
            KeyEvent.KEYCODE_DPAD_LEFT -> findViewById<Button>(R.id.feature_start).requestFocus()
            KeyEvent.KEYCODE_DPAD_RIGHT -> findViewById<Button>(R.id.feature_more).requestFocus()
            else -> featureActions.focusedChild?.performClick()
        }
        return true
    }

    private var pressedCard: Button? = null
    private val holdCard = Runnable {
        val held = pressedCard
        cancelPress()
        if (held != null && held === controlAt(selected) && hasWindowFocus()) inspectCard()
    }

    // screen: docs/screens/tv-home.screen.md#queue
    private fun inspectCard(full: Boolean = false) {
        val card = controlAt(selected) ?: return
        if (card.id == R.id.more || card.tag is HomeAction || libraryBusy) return
        (card.tag as? HomeLiveCard)?.let { live ->
            if (!live.station) {
                val feed = homeLive ?: return
                dialog = AlertDialog.Builder(this).setTitle(card.text)
                    .setPositiveButton(R.string.streams_remove) { _, _ ->
                        if (homeLive === feed) {
                            val key = if (live.record.optString("source") == "twitch")
                                "twitch:" + live.record.getString("channel") else live.key
                            feed.state = feed.state.removeReturn(key)
                            rememberStream(remove = key)
                            page?.let(::renderSearch)
                        }
                    }.setNegativeButton(R.string.cancel, null).show()
            }
            return
        }
        val video = card.tag as? String
        if (video != null) {
            val index = selected - tabs
            if (active == 1) submit(1, index)
            else if ((card.getTag(R.id.duration_label) as? VideoOverlay)?.live == true) addToQueue(index)
            else {
                val items = arrayOf(message(R.string.queue_add), message(R.string.yt_history_remove))
                dialog = AlertDialog.Builder(this).setTitle(card.text).choices(items) { _, choice ->
                    if (card === controlAt(index + tabs)) {
                        if (choice == 0) addToQueue(index) else confirmHistory(video, card.text.toString())
                    }
                }.show()
            }
            return
        }
        val ticket = request
        val shortcut = card.getTag(R.id.library_shortcut) as? String
        if (active == 2 && shortcut != null) {
            val name = getString(R.string.setting_summary, providerTitle(), card.text.lineSequence().first())
            settings.libraryOptions(preferences ?: return, shortcut, name) {
                if (ticket == request && card === controlAt(selected)) send(KeyEvent.KEYCODE_DPAD_CENTER)
            }
            return
        }
        val choice = if (combined) rendered.getOrNull(selected - tabs)?.firstOrNull() else null
        val fields = card.getTag(R.id.detail_summary) as? JSONObject
        if (fields == null) {
            if (card.getTag(R.id.feature_art) != null) notifyViewer(R.string.library_busy)
            else notifyViewer(R.string.library_error)
            return
        }
        val multiple = catalog == null && choice != null && rendered[selected - tabs].size > 1
        val still = when {
            active == 0 && card === featuredCard() -> heroImage
            active == 2 && card === previewCard -> findViewById<HomeBackdrop>(R.id.backdrop).currentStill
            else -> null
        }
        val row = if (combined) catalogRow(selected - tabs) else null
        val extras = linkedMapOf<Int, () -> Unit>()
        if (row != null && row.optString("showPath").isNotBlank()) {
            if (full) return openFolder(row, show = true)
            extras[R.string.go_to_show] = { if (ticket == request) openFolder(row, show = true) }
        }
        if (row != null && (row.optString("path").isNotBlank() || catalog != null && row.optBoolean("playable"))) extras[R.string.shuffle_play] = {
            if (ticket == request) {
                val current = catalog
                when {
                    row.optString("path").isNotBlank() -> openFolder(row, shuffle = true)
                    current != null && !current.home -> browseCatalog(current, shuffle = true)
                    else -> shuffleCatalog()
                }
            }
        }
        if (catalog != null && row?.optBoolean("watchable") == true && !catalogLoading) {
            val index = selected - tabs
            extras.putAll(watchedActions { setWatched(ticket, index, it) })
        }
        dialog = titleDetails(card, fields, multiple, scale, still, extras) { queue ->
            if (ticket != request || libraryBusy) return@titleDetails
            val index = selected - tabs
            if (choice != null && choice !in rendered.getOrNull(index).orEmpty()) return@titleDetails
            if (choice == null && card !== controlAt(selected)) return@titleDetails
            if (queue) addToQueue(index)
            else if (combined) activateSearch(index, fromDetails = true)
            else send(KeyEvent.KEYCODE_DPAD_CENTER)
        }
    }

    private fun cancelPress() {
        status.removeCallbacks(holdCard)
        pressedCard?.isPressed = false
        pressedCard = null
    }

    // screen: docs/screens/tv-home.screen.md#behaviours
    private val rail by lazy { DiscoveryRail(findViewById(R.id.rail_caption)) }

    private fun alignHomeRow(grid: GridLayout, animateRows: Boolean = motion) {
        if (shelves.enabled) {
            shelves.align(grid, selected - tabs, animateRows)
            return
        }
        val card = controlAt(selected) ?: return
        if (card.parent !== grid || !card.isLaidOut) {
            rail.clear()
            return
        }
        val lift = rail.position(grid, selected - tabs, preferences?.optBoolean("reduced_motion") == false)
        val margins = card.layoutParams as GridLayout.LayoutParams
        (grid.parent as android.widget.ScrollView).scrollTo(0, (card.top - margins.topMargin - lift).coerceAtLeast(0))
    }

    private var hoverTarget: Button? = null
    private val previewHover = Runnable {
        val card = hoverTarget
        hoverTarget = null
        if (card != null && card.isHovered && card.isShown && hasWindowFocus() && videoLayer == null) {
            val index = videoWindow?.indexOf(card)?.plus(tabs) ?: controls.indexOf(card)
            if (index >= tabs && index != selected) send(-4, index)
        }
    }

    private val shelves = BrowseShelves()
    private val rowContinuations = mutableSetOf<Int>()
    private var laterAvailable = false
    private var returning = false

    private fun configureShelves() {
        val scope = when {
            catalog?.home == true -> "library"
            active == 0 -> "home"
            active == 1 && section == 0 -> "videos"
            else -> ""
        }
        shelves.order = shelfOrder(preferences, scope)
        shelves.videos = scope == "videos"
        shelves.discovered = if (scope.isEmpty()) null else settings.discovered.getOrPut(scope) { linkedMapOf() }
    }

    private fun mountShelves() {
        configureShelves()
        val preview = active == 1 && sidebar.visible
        shelves.mount(findViewById(R.id.grid), controls.drop(tabs), scale, motion, preview, ::browseViewport)
        if (active == 1) status.text = if (preview) {
            (controlAt(tabs + shelves.lead)?.getTag(R.id.browse_shelf) as? Shelf)?.title.orEmpty().ifBlank { message(R.string.youtube) }
        } else ""
    }

    private fun browseViewport(index: Int) {
        loadNearby(index)
        pageNear(index)
    }

    private fun returnHome() {
        returning = true
        if (catalog != null || active != 0) enterHome() else focusPrimary()
    }

    private fun focusPrimary() {
        if (!returning || active != 0 || controlCount <= tabs) return
        returning = false
        send(-4, tabs + shelves.lead)
        if (featureActions.isShown && findViewById<Button>(R.id.feature_start).requestFocusFromTouch()) {
            page?.followHomeLead = true
            selectedButton.isSelected = false
        }
    }

    private var libraryAnchor: RowAnchor? = null

    // screen: docs/screens/tv-home.screen.md#library
    // spec: docs/architecture/vision.md#collection-navigation
    // Library settles rows like Home: the focused row meets the viewport top and the next row stays clipped below.
    private fun alignLibrary(animateRows: Boolean = motion) {
        val card = controlAt(selected) ?: return
        val grid = findViewById<GridLayout>(R.id.grid)
        if (card.parent !== grid || !card.isLaidOut) return
        val columns = grid.columnCount.coerceAtLeast(1)
        val anchor = RowAnchor(controls[tabs + (selected - tabs) / columns * columns], columns)
        val previous = libraryAnchor
        val replay = replaysSettle(previous, anchor, (previous?.lead as? View)?.parent === grid)
        libraryAnchor = anchor
        val margins = card.layoutParams as GridLayout.LayoutParams
        settleScroll(grid.parent as android.widget.ScrollView, rowTop(card.top, margins.topMargin), animateRows && replay)
    }

    private var pendingEdge: Button? = null
    private var waitingRight: Button? = null

    // spec: docs/specs/tv-prefetch.spec.md#intents
    // INV-UI-009
    private val warmTickets = PrefetchTickets()
    private val warmedRows = OncePerPage<Int>()
    private var warmedPage = false
    private var tabIntent: Triple<Int, Int, Long>? = null
    private var profileIntent: Pair<Long, Long>? = null
    private var preparedRecording: Pair<String, Long>? = null

    private fun warmAccount(kind: Int, index: Int, term: String = "", viewer: Long = owner) {
        if (viewer == 0L || isDestroyed) return
        startAccount()
        actions.offer(Action(kind, index, 0, term, viewer))
    }

    // spec: docs/specs/tv-prefetch.spec.md#library-worker
    private fun warmLibrary(route: String, term: String = "", viewer: Long = owner) {
        if (viewer == 0L || isDestroyed) return
        val payload = JSONObject().put("action", "warm").put("owner", viewer).put("term", term)
            .put("query", warmTickets.next()).put("route", route).put("shelf", "mixed").toString()
        libraryThread.execute { library(filesDir.absolutePath, "", payload) }
    }

    private fun prefetch(route: PrefetchRoute, viewer: Long = owner) {
        when (route) {
            PrefetchRoute.HOME -> {
                val plan = if (viewer == owner) homePlan() else HomePlan(local = true, account = true)
                if (plan.local) warmLibrary("home", viewer = viewer)
                if (plan.account) warmAccount(Warm.FEED, 0, viewer = viewer)
                // Home follows its feed with the broadcast rows and the Watch later row.
                if (plan.account) {
                    for (row in 41..43) warmAccount(Warm.BROADCASTS, row, viewer = viewer)
                    if (viewer != owner || visibleCategories.any { it.key == "later" }) warmAccount(Warm.FEED, 2, viewer = viewer)
                }
            }
            PrefetchRoute.LIBRARY -> warmLibrary("catalog", viewer = viewer)
            PrefetchRoute.VIDEOS -> {
                warmAccount(Warm.FEED, 0, viewer = viewer)
                warmAccount(Warm.FEED, 2, viewer = viewer)
            }
            PrefetchRoute.LIVE -> {
                warmAccount(Warm.BROADCASTS, 41, viewer = viewer)
                if (viewer == owner) {
                    for (row in 42..43) warmAccount(Warm.BROADCASTS, row)
                    twitchAccount.prefetch(owner, listOf("following", "popular", "categories"))
                }
            }
        }
    }

    // BP-NAV-015: the focused tab and the tab to its right. A newer intent replaces queued reads.
    private fun prefetchTabs() {
        if (owner == 0L || videoLayer != null || selected >= tabs) return
        val now = android.os.SystemClock.elapsedRealtime()
        val last = tabIntent
        if (last != null && last.first == selected && last.second == activeTab && now - last.third < 45_000) return
        tabIntent = Triple(selected, activeTab, now)
        dropQueuedPrefetch()
        prefetchRoutes(selected, activeTab).forEach { prefetch(it) }
    }

    // A recording whose queued preparation is discarded may be prepared again on its next focus.
    private fun dropQueuedPrefetch() {
        if (actions.removeIf { it.kind in Warm.kinds }) preparedRecording = null
    }

    // The profile page prefetches the destination that selecting this profile opens.
    private fun prefetchProfile(viewer: Long) {
        // The opening focus reports the same profile twice: once by the page and once by the focus change.
        val now = android.os.SystemClock.elapsedRealtime()
        val last = profileIntent
        if (last != null && last.first == viewer && now - last.second < 45_000) return
        profileIntent = viewer to now
        dropQueuedPrefetch()
        when {
            choosingForHome -> prefetch(PrefetchRoute.HOME, viewer)
            choosingForYouTube -> prefetch(PrefetchRoute.VIDEOS, viewer)
            choosingForStreams -> prefetch(PrefetchRoute.LIVE, viewer)
            choosingForTv || choosingForQueue || choosingForSearch -> Unit
            else -> prefetch(PrefetchRoute.LIBRARY, viewer)
        }
    }

    // The page after the one a shelf or grid already asked for, once per shown page.
    private fun prefetchPages(index: Int) {
        if (videoLayer != null || active !in 0..1 || catalog != null) return
        val row = shelves.key(index)?.removePrefix("yt:")?.toIntOrNull()
        if (row != null && row in rowContinuations && warmedRows.first(row)) warmAccount(Warm.ROW, row)
        if (moreAvailable && !warmedPage) {
            warmedPage = true
            warmAccount(Warm.PAGE, section)
        }
    }

    // Sustained focus prepares playback. Remote input never waits for it.
    private val prepareFocused = Runnable {
        val card = controlAt(selected) ?: return@Runnable
        if (selected < tabs || videoLayer != null || !hasWindowFocus() || managingHistory || owner == 0L) return@Runnable
        val live = (card.tag as? HomeLiveCard)?.takeUnless { it.station || it.alternatives.isNotEmpty() }?.record
        if (live != null) prepareBroadcast(live)
        else if (signedIn && active in listOf(0, 1, 3)) (card.tag as? String)?.let(::prepareRecording)
    }

    private fun prepareBroadcast(record: JSONObject) {
        if (videoLayer != null || owner == 0L) return
        if (record.optString("source") == "twitch") {
            record.optString("channel").takeIf { it.isNotEmpty() }?.let(twitchAccount::prepare)
        } else if (signedIn) prepareRecording(record.optString("video"))
    }

    private fun prepareRecording(video: String) {
        if (video.isEmpty()) return
        val now = android.os.SystemClock.elapsedRealtime()
        if (preparedRecording?.let { it.first == video && now - it.second < 240_000 } == true) return
        preparedRecording = video to now
        actions.removeIf { it.kind == Warm.RECORDING }
        warmAccount(Warm.RECORDING, 0, historyItem(video, java.util.UUID.randomUUID().toString()).toString())
    }

    private fun schedulePrepare() {
        status.removeCallbacks(prepareFocused)
        if (selected >= tabs && videoLayer == null) status.postDelayed(prepareFocused, PREPARE_DWELL_MS)
    }

    // spec: docs/specs/tv-prefetch.spec.md#opening-bytes
    private fun recordingPrepared(action: Action, result: JSONObject) {
        val video = recordingOf(action.term) ?: return
        if (!result.optBoolean("prepared")) {
            if (preparedRecording?.first == video) preparedRecording = null
            return
        }
        if (action.viewerId != owner || isDestroyed || preparedRecording?.first != video || result.optBoolean("live")) return
        // spec: docs/specs/tv-prefetch.spec.md#limits — Play may already have opened the player on this plan.
        if (videoLayer != null) return
        val address = result.optString("video").ifEmpty { return }
        HeadStart.prepare(owner, video, address, if (result.isNull("audio")) null else result.optString("audio").ifEmpty { null },
            result.optString("agent").ifEmpty { null })
    }

    private fun pageNear(index: Int, playing: Boolean = false) {
        if (catalog != null) return
        if (index < 0 || libraryBusy || videoLayer != null && !playing) return
        if (busy) {
            if (usesShelves) pendingEdge = controlAt(index + tabs)
            return
        }
        val nearBottom = if (shelves.enabled) shelves.nearBottom(index) else controlCount - tabs - index <= columns * 2
        val key = shelves.key(index)
        val row = key?.removePrefix("yt:")?.toIntOrNull()
        when {
            key == "later" && laterAvailable && shelves.nearEnd(index, columns) -> submit(40, 0)
            row != null && row in rowContinuations && shelves.nearEnd(index, columns) -> submit(36, row)
            moreAvailable && nearBottom && active == 2 -> libraryRequest("more", index)
            moreAvailable && nearBottom && active in 0..1 -> submit(5, section)
            else -> fillPreview(index)
        }
        prefetchPages(index)
    }

    // screen: docs/screens/tv-home.screen.md#for-you
    // One page per short carousel, so a provider that only repeats known videos cannot keep the cursor busy.
    private val previewFilled = mutableSetOf<String>()

    private fun fillPreview(index: Int) {
        if (busy || libraryBusy || catalog != null || videoLayer != null || !shelves.enabled || active !in 0..1) return
        val key = shelves.unfilled(index.coerceAtLeast(shelves.lead), columns) {
            it !in previewFilled && if (it == "later") laterAvailable else it.removePrefix("yt:").toIntOrNull() in rowContinuations
        } ?: return
        previewFilled.add(key)
        if (key == "later") submit(40, 0) else submit(36, key.removePrefix("yt:").toInt())
    }

    private fun send(key: Int, index: Int = -1, restored: Int = -1, animateRows: Boolean = motion) {
        if (active == 0) page?.followHomeLead = false
        if (selected == tabFor(7) && key == KeyEvent.KEYCODE_DPAD_DOWN) {
            if (active == 7) streamPage.enter() else selectStreams()
            return
        }
        if (selected == 6 && key == KeyEvent.KEYCODE_DPAD_DOWN) {
            if (owner == 0L) profilePicker(forTv = true) else enterTv()
            return
        }
        if (key in 19..23 || key == -1) showReturn = null
        waitingRight = null
        if (catalog != null && enterResults && catalogLoading && selected == activeTab &&
            (key == KeyEvent.KEYCODE_DPAD_CENTER || key == KeyEvent.KEYCODE_ENTER)) return
        hoverTarget?.removeCallbacks(previewHover)
        hoverTarget = null
        cancelPress()
        if (combined && libraryBusy) {
            if (key == KeyEvent.KEYCODE_BACK) {
                starts.invalidate()
                libraryBusy = false
                reloadCollection()
            }
            return
        }
        if (catalog != null && key == KeyEvent.KEYCODE_BACK) {
            val parent = catalog?.parent
            if (parent != null) browseCatalog(parent)
            else if (catalog?.caller != null) restoreCaller(catalog?.caller ?: return)
            else if (catalog?.path?.isNotEmpty() == true) returnHome()
            else if (selected >= tabs || !sidebar.visible) enterSidebar() else returnHome()
            return
        }
        if (active == 3 && key == KeyEvent.KEYCODE_BACK) {
            request++
            busy = false
            cancelBrowsing()
            loaded()
            status.text = page?.text ?: message(R.string.find_hint)
        }
        if (key == KeyEvent.KEYCODE_BACK && active == 2 && (selected >= tabs || emptyLibrary || (libraryBusy && provider.isNotEmpty()))) {
            if (libraryBusy) {
                request++
                libraryBusy = false
                loaded()
                status.text = libraryHeading ?: providerTitle()
                libraryMenu()
            }
            else libraryRequest("back")
            return
        }
        if (key == KeyEvent.KEYCODE_BACK && !featureActions.hasFocus()) {
            if (active == 1 && section != 0) openFeed()
            else if (active != 0 || selected >= tabs || selected != activeTab) returnHome()
            return
        }
        if (key in 19..23 || key == -1) returning = false
        val destination = if (key in 19..22) shelves.move(selected - tabs, key) else null
        if (destination != null && destination >= 0) {
            if (destination == selected - tabs && selectedButton.hasFocus()) {
                pageNear(destination)
                if (key == KeyEvent.KEYCODE_DPAD_RIGHT && busy && usesShelves) waitingRight = selectedButton
                return
            }
            send(-4, tabs + destination, animateRows = animateRows)
            return
        }
        val result = if (destination == -1) activeTab.toLong() else input(selected, activeTab, controlCount - tabs, findViewById<GridLayout>(R.id.grid).columnCount, key, index, restored)
        controlAt(selected)?.isSelected = false
        selected = result.toInt()
        if (videoWindow != null && selected >= tabs && controlAt(selected)?.parent == null) loadNearby()
        if (active == 0 && selected >= tabs) {
            val grid = findViewById<GridLayout>(R.id.grid)
            attachHomeBatch(grid, selected - tabs)
        }
        selectedButton.apply {
            isSelected = true
            requestFocus()
        }
        if (active == 0) {
            if (selected < tabs) rail.clear()
            else if (key in KeyEvent.KEYCODE_DPAD_UP..KeyEvent.KEYCODE_DPAD_RIGHT || index >= tabs) alignHomeRow(findViewById(R.id.grid), animateRows)
            feature()
        }
        if (selected < tabs && key == KeyEvent.KEYCODE_BACK) {
            (findViewById<GridLayout>(R.id.grid).parent as android.widget.ScrollView).scrollTo(0, 0)
        }
        if (active != 5 && (selected >= tabs || key == KeyEvent.KEYCODE_BACK)) loadNearby()
        if (active == 2 && selected >= tabs) {
            presentLibraryTitle()
            alignLibrary(animateRows)
        }
        if (active == 1 && shelves.enabled) shelves.align(findViewById(R.id.grid), selected - tabs, animateRows)
        if (key in 19..22 || key == -4) pageNear(selected - tabs)
        schedulePrepare()
        val command = (result ushr 32).toInt()
        if (command != 0) findViewById<NavigationBar>(R.id.navigation).dismissTip()
        if (command != 0 && active != 0 && !(command == 4 && selectedButton.tag == HomeAction.YOUTUBE)) setupReturn = null
        when (command) {
            1 -> { if (active != 5) resetGrid(); active = 5; discover() }
            2 -> settings.show(viewer, preferences)
            10 -> if (owner == 0L) profilePicker(forTv = true) else enterTv()
            11 -> selectStreams()
            5 -> when {
                owner == 0L -> profilePicker(forYouTube = true)
                active == 1 && sidebar.available -> enterSidebar()
                else -> openFeed()
            }
            6 -> if (owner != 0L) libraryMenu() else profilePicker()
            7 -> enterSearch()
            8 -> showQueue()
            9 -> if (catalog == null && active == 0 && preferences != null) homeMenu() else enterHome()
            4 -> if (active == 1 && selectedButton.tag == HomeAction.YOUTUBE) {
                beginYouTube()
            } else if (combined) activateSearch(selected - tabs) else if (active == 2) {
                libraryRequest("open", selected - tabs)
            } else if (active == 1) {
                val card = selectedButton
                if (managingHistory) confirmHistory(card.tag as? String ?: return, card.text.toString())
                else playVideo(selected - tabs)
            } else launch(tiles.getOrNull(selected - tabs)?.let { Intent.makeMainActivity(it.component) })
        }
        // An activation above may have changed the screen. Prefetch for the tab that still holds focus.
        if (command == 0) prefetchTabs()
    }

    private fun message(id: Int): String = getString(id)

    private fun launch(target: Intent?) {
        if (target == null || runCatching { startActivity(target) }.isFailure) {
            status.text = message(R.string.unavailable)
        }
    }

    private fun discover() {
        val ticket = ++request
        run {
            findViewById<GridLayout>(R.id.grid).columnCount = columns
            if (controls.size == tabs) {
                status.text = message(R.string.loading)
                loading(LoadingScene.Layout.APPS)
            }
        }
        worker.execute {
            val snapshot = runCatching {
                val manager = packageManager
                val apps = Intent(Intent.ACTION_MAIN).addCategory(Intent.CATEGORY_LEANBACK_LAUNCHER)
                val regular = if (manager.hasSystemFeature(android.content.pm.PackageManager.FEATURE_LEANBACK))
                    emptyList() else manager.queryIntentActivities(Intent(Intent.ACTION_MAIN).addCategory(Intent.CATEGORY_LAUNCHER), 0)
                val entries = (manager.queryIntentActivities(apps, 0) + regular)
                    .filter { it.activityInfo.packageName != packageName && it.activityInfo.exported }
                    .distinctBy { it.activityInfo.packageName }
                    .map {
                        Tile(ComponentName(it.activityInfo.packageName, it.activityInfo.name),
                            it.loadLabel(manager).toString(), it.loadIcon(manager))
                    }.sortedBy { it.label.lowercase() }
                entries
            }
            runOnUiThread {
                if (ticket == request && !isDestroyed) {
                    snapshot.onSuccess { entries ->
                        bind(entries)
                    }.onFailure { loaded(); status.text = message(R.string.failed) }
                }
            }
        }
    }

    // screen: docs/screens/tv-home.screen.md
    private fun thumbnailWidth(grid: GridLayout): Int {
        val root = findViewById<View>(R.id.home_content)
        val inner = resources.displayMetrics.widthPixels - root.paddingLeft - root.paddingRight - sidebar.width
        val inset = if (active in 0..2) 18 else 22
        return artWidth(inner, grid.columnCount, (inset * resources.displayMetrics.density).toInt())
    }

    private fun missingArtwork(card: Button, mark: ArtworkRequest) {
        if (isDestroyed || request != mark.ticket || card.getTag(R.id.feature_art) !== mark ||
            card.compoundDrawables[1] is TileArt || libraryArt == LibraryArt.TRACK) return
        val bounds = card.compoundDrawables[1]?.bounds ?: return
        val icon = when (libraryArt) {
            LibraryArt.SLEEVE -> R.drawable.player_music_note
            LibraryArt.POSTER -> R.drawable.vision_icon_library
            else -> R.drawable.player_tv
        }
        val symbol = getDrawable(icon)!!.mutate().apply { setTint(viewerPrimary()) }
        val size = minOf(symbol.intrinsicHeight, bounds.height() / 2)
        val art = android.graphics.drawable.LayerDrawable(arrayOf(getDrawable(R.drawable.artwork_missing), symbol))
        art.setLayerSize(1, size, size)
        art.setLayerGravity(1, android.view.Gravity.CENTER)
        art.bounds = bounds
        card.setCompoundDrawables(null, art, null, null)
    }

    private fun reserveArtwork(grid: GridLayout, card: Button) {
        val width = thumbnailWidth(grid)
        val slot = getDrawable(R.drawable.artwork_waiting)!!.mutate().apply {
            setBounds(0, 0, width, libraryArt.height(width))
        }
        card.setCompoundDrawables(null, slot, null, null)
    }

    private fun addCard(grid: GridLayout, card: Button, attach: Boolean = true) {
        val params = card.layoutParams as GridLayout.LayoutParams
        val baseSize = card.getTag(R.id.base_text_size) as? Float ?: card.textSize.also { card.setTag(R.id.base_text_size, it) }
        card.setTextSize(android.util.TypedValue.COMPLEX_UNIT_PX, baseSize * scale)
        params.rowSpec = GridLayout.spec(GridLayout.UNDEFINED)
        if (grid.columnCount == 1) {
            card.setBackgroundResource(R.drawable.tile)
            card.setTextColor(getColorStateList(R.color.rail_label))
            card.gravity = android.view.Gravity.CENTER_VERTICAL or android.view.Gravity.START
            val inset = (resources.displayMetrics.density * 18).toInt()
            card.setPaddingRelative(inset, 0, inset, 0)
            card.textSize = 18f * scale
            card.maxLines = 2
            params.height = (resources.displayMetrics.density * 54 * scale).toInt()
            params.width = 0
            params.columnSpec = GridLayout.spec(0, GridLayout.FILL, 1f)
            grid.addView(card, params)
            return
        }
        if (card.getTag(R.id.library_section) != null) {
            params.height = (resources.displayMetrics.density * 104 * scale).toInt()
        } else if (card.tag is HomeAction) {
            params.height = (resources.displayMetrics.density * 58 * scale).toInt()
        } else if (active != 5) {
            val compact = active in 0..2 && card.id != R.id.more
            if (compact) {
                card.setOnHoverListener { view, event ->
                    if (event.action == android.view.MotionEvent.ACTION_HOVER_ENTER) {
                        hoverTarget?.removeCallbacks(previewHover)
                        hoverTarget = card
                        view.postDelayed(previewHover, 160)
                    } else if (event.action == android.view.MotionEvent.ACTION_HOVER_EXIT && hoverTarget === view) {
                        view.removeCallbacks(previewHover)
                        hoverTarget = null
                    }
                    false
                }
                val pad = (resources.displayMetrics.density * 4).toInt()
                card.textSize = 14f * scale
                val lower = (resources.displayMetrics.density * 54 * scale).toInt() - pad * 2 +
                    ((card as? YouTubeCard)?.creditHeight ?: 0)
                card.background = android.graphics.drawable.InsetDrawable(getDrawable(R.drawable.portrait_focus), 0, 0, 0, lower)
                card.setTextColor(getColor(R.color.foreground))
                card.setPadding(pad, pad, pad, pad)
            }
            if (card.id != R.id.more) {
                val existing = card.compoundDrawables[1] as? TileArt
                if (existing == null) reserveArtwork(grid, card)
                else {
                    val width = thumbnailWidth(grid)
                    existing.setBounds(0, 0, width, libraryArt.height(width))
                    card.setCompoundDrawables(null, existing, null, null)
                }
            }
            val space = (resources.displayMetrics.density * (if (compact) 54 else 68) * scale).toInt()
            params.height = libraryArt.height(thumbnailWidth(grid)) + space + ((card as? YouTubeCard)?.creditHeight ?: 0)
        }
        val available = resources.displayMetrics.widthPixels - sidebar.width -
            (findViewById<View>(R.id.home_content)).let { it.paddingLeft + it.paddingRight }
        params.width = (available / grid.columnCount - params.leftMargin - params.rightMargin).coerceAtLeast(1)
        params.columnSpec = GridLayout.spec(GridLayout.UNDEFINED, GridLayout.FILL)
        if (attach) grid.addView(card, params)
    }

    private fun bind(entries: List<Tile>) {
        loaded()
        val old = tiles.getOrNull(selected - tabs)?.component?.packageName
        val restored = entries.indexOfFirst { it.component.packageName == old }
        val grid = findViewById<GridLayout>(R.id.grid)
        grid.removeAllViews()
        val buttons = entries.mapIndexed { index, entry ->
            val button = layoutInflater.inflate(R.layout.tile, grid, false) as Button
            val size = (resources.displayMetrics.density * 56).toInt()
            entry.icon.setBounds(0, 0, size, size)
            button.setCompoundDrawables(null, entry.icon, null, null)
            button.text = entry.label
            button.setOnClickListener { send(-1, index + tabs) }
            addCard(grid, button)
            button
        }
        controls = controls.take(tabs) + buttons
        status.text = message(if (entries.isEmpty()) R.string.empty else R.string.installed)
        send(-2, entries.size, restored)
        tiles = entries
    }

    // screen: docs/screens/youtube-home.screen.md
    private external fun account(directory: String, data: String, registration: ByteArray)
    private external fun thumbnail(url: String): ByteArray?
    private val accountWorker = Executors.newSingleThreadExecutor()
    private val community = Community()
    private val artwork = Executors.newFixedThreadPool(3)
    private data class Action(val kind: Int, val index: Int, val generation: Long, val term: String = "", val viewerId: Long = 0,
        val choice: Int? = null, val background: Boolean = false,
        val lookup: CompletableFuture<JSONObject>? = null)
    private val actions = LinkedBlockingQueue<Action>()
    private lateinit var current: Action
    private var active = 0
        set(value) {
            if (field == 6 && value != 6) liveTv.exit()
            if (field == 7 && value != 7) {
                status.removeCallbacks(returnCheck)
                streamPage.exit()
                twitchAccount.cancel()
            }
            controls.take(tabs).forEach { it.isActivated = false }
            field = value
            controls[tabFor(value)].isActivated = true
            // A tab that keeps focus after its screen opens still prefetches its right neighbour.
            status.removeCallbacks(settledTabs)
            status.postDelayed(settledTabs, 1200)
        }
    private val settledTabs = Runnable { if (!isDestroyed && hasWindowFocus()) prefetchTabs() }
    private var started = false
    private var signedIn = false
    private var busy = false
    private var dialog: android.app.Dialog? = null

    private fun nextAction(): Int {
        do {
            current = actions.take()
            val skipped = if (current.background && current.index == -1 &&
                (current.kind == 1 || current.kind == 35 || current.kind == 44)) {
                // Rating, channel shelf and audience reads belong to one player. Never drop writes.
                current.generation != playbackGeneration
            } else (current.lookup != null || current.kind in Warm.kinds) && !itemCurrent()
            if (skipped && current.kind == Warm.RECORDING) runOnUiThread { preparedRecording = null }
        } while (skipped)
        return current.kind
    }

    private fun Action.read() = QueuedRead(kind, index, term)

    // spec: docs/specs/tv-prefetch.spec.md#handover
    private fun itemCurrent() = current.lookup?.let {
        current.generation == playbackGeneration && !it.isDone
    } ?: if (current.kind in Warm.kinds) prefetchCurrent(current.read(), actions.map { it.read() })
        else (current.generation == request && (current.kind != 46 || actions.isEmpty()))
    private fun itemOwner() = current.viewerId
    private fun itemIndex() = current.index
    private fun itemQuery() = current.choice?.let { "${current.term}|$it" } ?: current.term
    private var section = 0
    private var term = ""
    private val sections = youtubeSections
    private val usesShelves get() = active == 0 ||
        (active == 1 && (section == 0 || sections[section] == R.string.yt_lives))

    // screen: docs/screens/youtube-home.screen.md#tv-collections
    private var previewFeed: Runnable? = null
    private var readingFeed = false

    private fun cancelFeedPreview() {
        previewFeed?.let { status.removeCallbacks(it) }
        previewFeed = null
        focusFeed = false
        if (!readingFeed) return
        readingFeed = false
        request++
        cancelBrowsing()
        busy = false
        loaded()
        status.text = message(if (section == 0) R.string.youtube else sections[section])
    }

    private fun previewCollection(index: Int) {
        // BP-NAV-015: the collection below the focused one. Search needs a term, so it is never prefetched.
        if (index + 1 < sections.lastIndex) {
            actions.removeIf { it.kind == Warm.FEED }
            warmAccount(Warm.FEED, index + 1)
        }
        if (index == section && (readingFeed || controlCount > tabs)) {
            previewFeed?.let { status.removeCallbacks(it) }
            previewFeed = null
            return
        }
        cancelFeedPreview()
        if (index >= sections.lastIndex) return
        previewFeed = Runnable {
            previewFeed = null
            if (active == 1 && sidebar.focused) openFeed(index)
        }.also { status.postDelayed(it, resources.getInteger(R.integer.collection_intent).toLong()) }
    }

    private fun enterFeed() {
        focusFeed = false
        if (controlCount <= tabs) return
        resizeCollection(false)
        leaveSidebar(true)
    }

    private fun collections() {
        sidebar.show((sections + listOf(R.string.yt_history_manage, R.string.yt_disconnect)).map { message(it) }, section, scale, motion,
            preview = ::previewCollection, leave = { if (!focusFeed) cancelFeedPreview() }) { index ->
            previewFeed?.let { status.removeCallbacks(it) }
            previewFeed = null
            when (index) {
                sections.size + 1 -> disconnectYouTube()
                sections.size -> openFeed(sections.indexOf(R.string.yt_history), focus = true, manage = true)
                sections.lastIndex -> search()
                section -> when {
                    readingFeed -> focusFeed = true
                    controlCount > tabs -> enterFeed()
                    else -> openFeed(index, focus = true)
                }
                else -> openFeed(index, focus = true)
            }
        }
        findViewById<GridLayout>(R.id.grid).columnCount = columns
    }

    private fun search() {
        val field = EditText(this).apply {
            setSingleLine()
            hint = message(R.string.yt_search)
            imeOptions = EditorInfo.IME_ACTION_SEARCH or EditorInfo.IME_FLAG_NO_PERSONALIZED_LEARNING
            setText(term)
            selectAll()
        }
        val prompt = AlertDialog.Builder(this).setView(field).setPositiveButton(R.string.yt_search, null)
            .setNegativeButton(R.string.cancel, null).show()
        dialog = prompt
        val submitSearch = {
            val query = field.text.toString().trim()
            if (query.isNotEmpty()) {
                prompt.dismiss()
                openFeed(sections.lastIndex, query, true)
            }
        }
        prompt.getButton(AlertDialog.BUTTON_POSITIVE).setOnClickListener { submitSearch() }
        field.setOnEditorActionListener { _, action, _ ->
            if (action == EditorInfo.IME_ACTION_SEARCH) { submitSearch(); true } else false
        }
        field.requestFocus()
    }

    // screen: docs/screens/tv-home.screen.md#library
    private var libraryHeading: String? = null
    private var emptyLibrary = false

    // A confirmed History edit and a final playback report still belong to their original account.
    private fun cancelBrowsing() {
        community.clear()
        status.removeCallbacks(fillCredits)
        creditAction = null
        actions.removeIf { it.kind >= 0 && it.kind != 6 && it.kind != 12 && it.kind != 45 }
    }

    // screen: docs/screens/tv-home.screen.md#featured-artwork
    private val orbit by lazy { findViewById<OrbitBackdrop>(R.id.orbit_backdrop) }

    private fun backdropMotion(): Boolean? =
        if (videoLayer != null || saver.visible) null
        else motion && android.animation.ValueAnimator.areAnimatorsEnabled()

    private fun refreshBackdrops() {
        orbit.refresh()
        findViewById<OrbitBackdrop>(R.id.settings_backdrop)?.refresh()
    }

    private val setup by lazy { ServiceSetup(findViewById(R.id.service_setup), orbit) }

    private fun resetGrid(keepSidebar: Boolean = false) {
        closeFinder()
        setup.hide()
        historyPrompt?.dismiss()
        managingHistory = false
        showReturn = null
        if (homeLive != null) {
            homeLive = null
            homeButtons.clear()
            liveTv.leaveHome()
            status.removeCallbacks(returnCheck)
        }
        (findViewById<View>(R.id.feature_art).parent as View).visibility = View.VISIBLE
        findViewById<HomeBackdrop>(R.id.backdrop).reserve(0)
        waitingRight = null
        if (catalogLoading) {
            val cancel = JSONObject().put("action", "cancelCatalog").put("query", page?.ticket)
                .put("owner", owner).put("term", "").toString()
            libraryThread.execute { library(filesDir.absolutePath, "", cancel) }
            catalogLoading = false
        }
        previewFeed?.let { status.removeCallbacks(it) }
        previewFeed = null
        readingFeed = false
        focusFeed = false
        loaded()
        if (!keepSidebar) {
            cancelCategoryPreview()
            sidebar.hide()
            if (catalog != null) {
                controls[tabFor(2)].isActivated = active == 2
                catalog = null
                catalogLoading = false
                enterResults = false
            }
        }
        videoWindow?.reset()
        videoWindow = null
        shelves.clear()
        pendingEdge = null
        laterAvailable = false
        rowContinuations.clear()
        previewFilled.clear()
        warmedRows.clear()
        warmedPage = false
        status.removeCallbacks(prepareFocused)
        pagingVideos = false
        moreAvailable = false
        parentStill = null
        libraryArt = LibraryArt.STILL
        previewCard = null
        previewRevision++
        libraryPreview?.hide()
        rail.clear()
        endChange()
        cancelPress()
        checking = null
        discussion.close()
        findViewById<View>(R.id.feature).visibility = View.GONE
        findViewById<android.widget.ImageView>(R.id.feature_art).setImageDrawable(null)
        findViewById<HomeBackdrop>(R.id.backdrop).show(null, false, false)
        findViewById<NavigationBar>(R.id.navigation).sample(null)
        resetLogo()
        findViewById<TextView>(R.id.headline).text = ""
        pictured.forEach { (it.getTag(R.id.feature_art) as? ArtworkRequest)?.cancelled = true }
        pictured.clear()
        boundPage = null
        boundVideos = null
        emptyLibrary = false
        libraryHeading = null
        controls = controls.take(tabs)
        findViewById<GridLayout>(R.id.grid).apply {
            removeAllViews()
            columnCount = columns
        }
        findViewById<android.widget.ImageView>(R.id.album_sleeve).apply {
            visibility = View.GONE
            setImageDrawable(null)
        }
        cancelBrowsing()
        busy = false
    }

    private var pagingVideos = false

    private fun submit(kind: Int, index: Int) {
        if (busy) return
        busy = true
        pagingVideos = kind == 5 || kind == 36 || kind == 39 || kind == 40 || kind == 56
        actions.offer(Action(kind, index, request, term, owner))
    }

    private var focusFeed = false
    private var moreAvailable = false
    private var parentStill: android.graphics.Bitmap? = null

    private fun openFeed(index: Int = 0, query: String = "", focus: Boolean = false, manage: Boolean = false) {
        val keep = active == 1 && sidebar.visible
        request++
        active = 1
        section = index
        term = query
        controlAt(selected)?.isSelected = false
        resetGrid(keepSidebar = keep)
        selected = activeTab
        focusFeed = focus
        readingFeed = true
        status.text = message(R.string.yt_loading)
        if (keep) sidebar.mark(index) else {
            collections()
            enterSidebar()
        }
        managingHistory = manage
        loading(LoadingScene.Layout.GRID)
        startAccount()
        submit(0, section)
    }

    // spec: docs/specs/youtube-source.spec.md#device-authorization
    private val youtubeRegistration by lazy { YouTubeRegistration.loadState(this) }

    private fun startAccount() {
        if (!started) {
            started = true
            accountWorker.execute {
                val data = if (DEVELOPMENT && applicationInfo.flags and ApplicationInfo.FLAG_DEBUGGABLE != 0) {
                    val pipe = File(filesDir, "youtube-in")
                    if (pipe.exists()) runCatching { pipe.bufferedReader().use { it.readLine() } }.getOrNull() else null
                } else null
                val registration = youtubeRegistration.workerBytes()
                try {
                    account(filesDir.absolutePath, data.orEmpty(), registration)
                } finally {
                    registration.fill(0)
                }
            }
        }
    }

    // screen: docs/screens/youtube-library.screen.md#tv-connection
    private var serviceRequest: Long? = null

    // screen: docs/screens/youtube-channel-picker.screen.md
    private var channelPicker: YouTubeChannelPicker? = null
    private val channelPrompts = ChannelPrompts<Action>()

    private fun chooseYouTubeChannel(fromSettings: Boolean = false, paired: Boolean = false) {
        val viewerId = owner
        val generation = request
        channelPrompts.open(viewerId)
        startAccount()
        val picker = YouTubeChannelPicker(this, scale, viewerPrimary(), glass, { url, publish ->
            artwork.execute {
                val bitmap = thumbnail(url)?.let { videoBitmap(it, 352) }
                if (bitmap != null) runOnUiThread { publish(bitmap) }
            }
        }, { kind, index, ticket ->
            val action = Action(kind, index, generation, ticket, viewerId)
            channelPrompts.pending = action
            actions.offer(action)
        }) { saved ->
            channelPrompts.pending = null
            channelPicker = null
            if (owner == viewerId && request == generation && !isDestroyed) {
                if (saved) {
                    HeadStart.clear()
                    preparedRecording = null
                    tabIntent = null
                    dropQueuedPrefetch()
                }
                when {
                    fromSettings -> returnToYouTubeService()
                    active == 7 -> refreshStreams()
                    paired || active == 1 -> openFeed()
                    else -> enterHome()
                }
            }
        }
        channelPicker = picker
        dialog = picker.open()
    }

    private fun youtubeService(disconnect: Boolean) {
        setupReturn = null
        if (disconnect) {
            request++
            active = 1
            resetGrid()
            leaveSidebar(false)
            startAccount()
            status.text = message(R.string.yt_check)
            submit(13, 0)
        } else openFeed()
        serviceRequest = request
    }

    private fun returnToYouTubeService() {
        serviceRequest = null
        enterHome()
        settings.connections(viewer, preferences, selected = Service.YOUTUBE.ordinal)
    }

    private fun youtubeFailure(action: Action, result: JSONObject) {
        if (result.optBoolean("needClient")) {
            setupYouTubePhone(action, denied = result.optBoolean("clientDenied"))
            return
        }
        val notice = when {
            result.optBoolean("unpaired") -> R.string.yt_unpaired
            result.optBoolean("expired") -> R.string.library_expired
            else -> R.string.yt_connection_failed
        }
        status.text = message(notice)
        dialog = AlertDialog.Builder(this).setTitle(R.string.youtube).setMessage(notice)
            .setNegativeButton(R.string.cancel) { sheet, _ -> sheet.cancel() }
            .setOnCancelListener { if (request == action.generation) returnToYouTubeService() }
            .setPositiveButton(R.string.retry) { _, _ ->
                if (request == action.generation) youtubeService(action.kind == 13)
            }.show()
    }

    // screen: docs/screens/service-pairing.screen.md#data
    // spec: docs/specs/youtube-source.spec.md#device-authorization
    private fun setupYouTubePhone(action: Action, denied: Boolean) {
        val ticket = action.generation
        if (ticket != request) return
        youtubePhone.start(
            denied = denied,
            onSubmitted = { payload ->
                if (request == ticket && !isDestroyed) {
                    if (setup.view.isShown) setup.describe(R.string.yt_check)
                    else if (active != 7) status.text = message(R.string.yt_check)
                    busy = true
                    actions.offer(Action(14, 0, ticket, payload, owner))
                }
            },
            onCancelled = {
                if (request == ticket && !isDestroyed) {
                    request++
                    busy = false
                    when {
                        serviceRequest == ticket -> returnToYouTubeService()
                        active == 7 -> refreshStreams()
                        setupReturn != null -> enterHome()
                        active == 1 -> connectYouTube()
                    }
                }
            }
        )
    }

    private fun connectYouTube(needClient: Boolean = false, clientDenied: Boolean = false, action: Action? = null) {
        val immediate = serviceRequest == request || setupReturn != null || active == 7
        if (immediate) {
            if (needClient && action != null) setupYouTubePhone(action, denied = clientDenied)
            else beginYouTube()
            return
        }
        if (controlCount > tabs) resetGrid()
        showSetup(R.string.youtube, R.string.setup_youtube, listOf(HomeAction.YOUTUBE))
        send(-4, tabs)
    }

    private fun beginYouTube() {
        if (busy) return
        if (setup.view.isShown) setup.describe(R.string.yt_check)
        else if (active != 7) status.text = message(R.string.yt_check)
        submit(10, 0)
    }

    private fun disconnectYouTube() {
        dialog = AlertDialog.Builder(this).setTitle(R.string.yt_disconnect)
            .setNegativeButton(R.string.cancel, null)
            .setPositiveButton(R.string.disconnect) { _, _ -> submit(13, 0) }.show()
    }

    // screen: docs/screens/youtube-library.screen.md#tv-connection
    private fun youtubePairing(action: Action, result: JSONObject) {
        val ticket = action.generation
        if (result.has("delay")) {
            if (result.has("code")) {
                val offer = PairingOffer.youtube(result.getString("code"), result.getString("url"))
                dialog = ServicePairing(this, offer, libraryThread) {
                    if (request == ticket) {
                        request++
                        busy = false
                        actions.offer(Action(12, 0, ticket, viewerId = owner))
                        if (active == 1 && setupReturn == null && serviceRequest != ticket) connectYouTube()
                        when {
                            serviceRequest == ticket -> returnToYouTubeService()
                            active == 7 -> refreshStreams()
                            setupReturn != null -> enterHome()
                        }
                    }
                }.also { it.show() }
            }
            status.postDelayed({
                if (ticket == request && (active == 1 || active == 7) && dialog?.isShowing == true && !isDestroyed) submit(11, 0)
            }, result.getLong("delay").coerceIn(1, 3600) * 1000)
            return
        }
        dialog?.dismiss()
        when {
            result.optBoolean("savedClient") -> beginYouTube()
            result.optBoolean("needClient") -> setupYouTubePhone(action, denied = result.optBoolean("clientDenied"))
            result.optBoolean("connected") -> {
                setupReturn = null
                signedIn = true
                if (result.optBoolean("chooseChannel")) chooseYouTubeChannel(paired = true)
                else if (active == 7) refreshStreams() else openFeed()
            }
            result.optBoolean("disconnected") -> {
                rememberStream(forget = "youtube:")
                signedIn = false
                request++
                resetGrid()
                if (serviceRequest == ticket) returnToYouTubeService() else connectYouTube()
            }
            serviceRequest == ticket -> youtubeFailure(action, result)
            active == 1 && setup.view.isShown -> {
                val notice = when {
                    result.optBoolean("cancelled") -> R.string.setup_youtube
                    result.optBoolean("unpaired") -> R.string.yt_unpaired
                    result.optBoolean("expired") -> R.string.library_expired
                    else -> R.string.yt_connection_failed
                }
                setup.describe(notice)
            }
            result.optBoolean("cancelled") -> status.text = message(R.string.yt_account)
            result.optBoolean("expired") -> status.text = message(R.string.library_expired)
            else -> status.text = message(R.string.yt_failed)
        }
    }

    private val discussion = Discussion(this, loadBadges = { id, done -> twitchAccount.read("badges", id, done) }) { kind, index, ticket, video ->
        actions.offer(Action(kind, index, ticket, video, owner))
    }

    private fun deliver(data: String) {
        val result = JSONObject(data)
        val action = current
        action.lookup?.let {
            it.complete(result)
            return
        }
        runOnUiThread {
            if (action.kind in Warm.kinds) {
                if (action.kind == Warm.RECORDING) recordingPrepared(action, result)
                return@runOnUiThread
            }
            if (action.kind == 45) {
                if (historyPending === action) historyPending = null
                if (action.viewerId == owner && !isDestroyed) historyResult(action, result)
                return@runOnUiThread
            }
            if (action.viewerId != owner || isDestroyed) return@runOnUiThread
            if (action.kind == 54 || action.kind == 55) {
                if (channelPrompts.accepts(action, action.generation, request)) channelPicker?.reply(action.kind, result)
                return@runOnUiThread
            }
            if (action.kind == 46) {
                receiveCredit(action, result)
                return@runOnUiThread
            }
            // screen: docs/screens/tv-search.screen.md#hooks-and-callbacks
            if (action.kind == 47) {
                if (openingChannel !== action) return@runOnUiThread
                openingChannel = null
                if (action.generation != request || !finder.visible || videoLayer != null) return@runOnUiThread
                if (result.has("ticket")) channelMenu(null, result) else notifyViewer(R.string.find_failed)
                return@runOnUiThread
            }
            if (action.kind == 57 || action.kind == 38 || action.kind in 30..31) {
                val page = channelPage?.takeIf { it.visit.ticket == action.index }
                val visit = page?.visit ?: playbackChannel?.takeIf { it.ticket == action.index } ?: return@runOnUiThread
                when {
                    action.kind == 57 -> {
                        val previous = visit.rows.size
                        visit.playlist(result)
                        page?.refreshPlaylists(previous)
                    }
                    result.optBoolean("error") || result.optBoolean("signIn") -> {
                        if (action.kind == 38) visit.pending = false else page?.subscription(visit.state.optBoolean("subscribed"))
                        notifyViewer(R.string.yt_change_failed)
                    }
                    action.kind == 38 -> {
                        val previous = visit.uploads.items.size
                        visit.append(result)
                        page?.refreshUploads(previous)
                    }
                    else -> {
                        visit.state.put("subscribed", result.getBoolean("subscribed"))
                        page?.subscription(result.getBoolean("subscribed"))
                        notifyViewer(if (result.getBoolean("subscribed")) R.string.yt_subscribed else R.string.yt_unsubscribed)
                    }
                }
                return@runOnUiThread
            }
            if (action.kind in 10..14 && active == 7) {
                if (action.generation == request) {
                    busy = false
                    youtubePairing(action, result)
                    if (result.optBoolean("error") && !result.optBoolean("needClient")) notifyViewer(R.string.yt_failed)
                }
                return@runOnUiThread
            }
            if (action.kind == 44) {
                if (action.generation == playbackGeneration && action.term == youtubePlaying) {
                    val count = result.opt("views") as? String
                    if (!count.isNullOrBlank()) videoLayer?.findViewById<TextView>(R.id.videoMeta)?.apply {
                        text = youtubeAudience(result)
                        visibility = View.VISIBLE
                    }
                    videoLayer?.postDelayed(audienceCheck, AUDIENCE_INTERVAL_MS)
                }
                return@runOnUiThread
            }
            if (action.kind in 41..43 && active == 0 && action.generation == request) {
                val feed = homeLive ?: return@runOnUiThread
                val name = when (action.kind) { 41 -> "youtube"; 42 -> "discovery"; else -> "history" }
                homeBroadcasts(feed, name, result)
                if (action.kind == 41 && !result.optBoolean("signIn") && !result.optBoolean("unpaired")) {
                    actions.offer(action.copy(kind = 42))
                    if (!action.background) actions.offer(action.copy(kind = 43))
                }
                return@runOnUiThread
            }
            if (action.background && action.kind in 41..42) {
                if (active == 7 && action.generation == request)
                    publishStreams(if (action.kind == 41) "youtube" else "discovery", result)
                return@runOnUiThread
            }
            if (action.kind in 41..43) {
                if (active == 7 && action.generation == request) streamYouTube(action.kind, result)
                return@runOnUiThread
            }
            if (action.kind == 35) {
                val pending = channelReply
                if (pending != null && pending.first === action) {
                    channelReply = null
                    if (signedIn && checkCurrent(action)) pending.second(result)
                }
                return@runOnUiThread
            }
            if (action.kind == 34) {
                if (checking !== action || !checkCurrent(action)) return@runOnUiThread
                checking = null
                if (result.optBoolean("checking")) scheduleCheck(action)
                else if (result.has("saved")) notifyViewer(if (result.getBoolean("saved")) R.string.yt_in_list else R.string.yt_out_list)
                else notifyViewer(R.string.yt_change_failed)
                return@runOnUiThread
            }
            if (action.kind in 20..27 || action.kind == 37) {
                discussion.receive(action.generation, action.kind, result)
                return@runOnUiThread
            }
            if (action.kind == 6) {
                if (DEVELOPMENT && applicationInfo.flags and ApplicationInfo.FLAG_DEBUGGABLE != 0) {
                    PlaybackTrace.history(action.generation, result.optBoolean("reported"))
                }
                if (action.generation == playbackGeneration && !isDestroyed && !result.optBoolean("reported")) {
                    status.text = message(R.string.progress_failed)
                }
                return@runOnUiThread
            }
            if (action.index == -1) {
                if (action.generation == playbackGeneration && action.term == youtubePlaying && !isDestroyed) {
                    if (!action.background) accountPending = false
                    if (!action.background || !result.optBoolean("error")) accountResult(action, result)
                }
                return@runOnUiThread
            }
            if (action.generation != request || isDestroyed) return@runOnUiThread
            if (action.kind == 0) signedIn = result.has("videos")
            if (action.kind == 0 && signedIn) serviceRequest = null
            if (action.kind == 0 && signedIn && result.optBoolean("chooseChannel") &&
                active in 0..1 && channelPrompts.shouldAsk(owner) && !settings.visible && videoLayer == null && dialog?.isShowing != true) {
                chooseYouTubeChannel()
                return@runOnUiThread
            }
            if (action.kind in listOf(0, 5, 36, 39, 40, 56) && result.has("videos")) {
                if (usesShelves) {
                    status.postOnAnimation { presentVideos(action, result, 0) }
                    return@runOnUiThread
                }
                moreAvailable = result.optBoolean("more")
            }
            if (pagingVideos && action.kind in listOf(5, 36, 39, 40, 56)) {
                pagingVideos = false
                if (!usesShelves && videoLayer != null) {
                    busy = false
                    if (result.has("videos")) {
                        if (combined) {
                            page?.append(result)
                            boundVideos = page?.videos
                        }
                        bindVideos(result, true)
                    } else notifyViewer(R.string.yt_more_failed)
                    refreshVideoSteps()
                    return@runOnUiThread
                }
            }
            if (usesShelves && action.kind in listOf(5, 36, 39, 40, 56)) {
                // A failed background read must not resize the viewport or drop a later input.
                busy = false
                if (action.kind != 39 && action.kind != 56) notifyViewer(R.string.yt_more_failed)
                // The page prefetch held back for the context reads starts once their chain ends.
                if (!readContext(action.kind) && action.kind in listOf(39, 56) && selected >= tabs) prefetchPages(selected - tabs)
                recheckEdge()
                videoLayer?.let(::finishDirect)
                return@runOnUiThread
            }
            if (combined) {
                busy = false
                page?.let { search ->
                    if (action.kind == 0) search.account(result)
                    else if (result.has("videos")) search.append(result)
                    renderSearch(search)
                }
                return@runOnUiThread
            }
            if (active != 1) return@runOnUiThread
            if (action.kind == 0) {
                readingFeed = false
                loaded()
                if (!result.has("videos")) focusFeed = false
            }
            busy = false
            when {
                action.kind in 10..14 -> youtubePairing(action, result)
                result.optBoolean("signIn") || (action.kind == 0 && (result.optBoolean("unpaired") || result.optBoolean("needClient"))) -> {
                    signedIn = false
                    sidebar.hide()
                    leaveSidebar(false)
                    connectYouTube(
                        needClient = result.optBoolean("needClient"),
                        clientDenied = result.optBoolean("clientDenied"),
                        action = action
                    )
                }
                action.kind in 7..9 || action.kind in 29..33 -> accountResult(action, result)
                action.kind == 0 && serviceRequest == request && result.optBoolean("error") -> {
                    sidebar.hide()
                    leaveSidebar(false)
                    youtubeFailure(action, result)
                }
                result.optBoolean("error") && action.kind == 5 -> status.text = message(R.string.yt_more_failed)
                result.optBoolean("error") -> status.text = message(if (action.kind == 0) R.string.yt_failed else R.string.yt_error)
                action.kind == 0 || action.kind == 5 || action.kind == 36 -> bindVideos(result, action.kind != 0)
                action.kind == 1 && selected == action.index + tabs -> showActions(action.index, result)
                action.kind > 1 -> status.text = message(R.string.yt_saved)
            }
        }
    }

    // screen: docs/screens/youtube-home.screen.md#android-account-check
    private var accountPending = false
    private var checking: Action? = null
    private var checkAttempt = 0
    private val checkDelays = longArrayOf(2000, 5000, 10000, 15000)

    private fun checkCurrent(action: Action) = !isDestroyed && action.viewerId == owner &&
        if (action.index < 0) action.generation == playbackGeneration && action.term == youtubePlaying
        else action.generation == request && active == 1

    private fun scheduleCheck(action: Action) {
        if (action.kind != 34) {
            checkAttempt = 0
            notifyViewer(R.string.yt_wait_list)
        }
        if (checkAttempt >= checkDelays.size) {
            notifyViewer(R.string.yt_change_failed)
            return
        }
        val read = action.copy(kind = 34, choice = null)
        checking = read
        status.postDelayed({
            if (checking === read && checkCurrent(read)) actions.offer(read)
        }, checkDelays[checkAttempt++])
    }

    private fun accountAction(kind: Int, index: Int, choice: Int? = null): Boolean {
        if (index >= 0) {
            if (busy) return false
            if (kind in 7..9 || kind in 29..33) checking = null
            busy = true
            notifyViewer(R.string.yt_check)
            return actions.offer(Action(kind, index, request, "", owner, choice = choice))
        }
        val video = youtubePlaying ?: return false
        if (!signedIn) { notifyViewer(R.string.yt_account); return false }
        if (accountPending) return false
        if (kind in 7..9 || kind in 29..33) checking = null
        accountPending = true
        notifyViewer(R.string.yt_check)
        return actions.offer(Action(kind, -1, playbackGeneration, video, owner, choice = choice))
    }

    private fun accountSheet(index: Int, builder: AlertDialog.Builder) {
        if (index == -1) optionSheet(builder) else dialog = builder.show()
    }

    private fun accountResult(action: Action, state: JSONObject) {
        val index = action.index
        when {
            state.optBoolean("signIn") -> notifyViewer(R.string.yt_account)
            state.optBoolean("error") -> notifyViewer(R.string.yt_change_failed)
            state.optBoolean("checking") -> scheduleCheck(action)
            index >= 0 && selected != index + tabs -> return
            index == -1 && action.kind in 1..4 -> {
                rating = when {
                    state.optBoolean("liked") -> 2
                    state.optBoolean("disliked") -> 4
                    else -> 1
                }
                if (action.kind != 1) notifyViewer(R.string.yt_saved)
                videoLayer?.let(::renderPlayback)
            }
            action.kind == 1 -> showActions(index, state)
            action.kind == 29 -> channelMenu(index, state)
            action.kind == 32 -> playlistMenu(index, state)
            action.kind == 33 -> notifyViewer(if (state.getBoolean("saved")) R.string.yt_in_list else R.string.yt_out_list)
            action.kind == 8 -> notifyViewer(R.string.yt_added_later)
            action.kind == 9 -> notifyViewer(R.string.yt_removed_later)
            else -> notifyViewer(R.string.yt_saved)
        }
    }

    private var channelPage: ChannelPage? = null
    private var openingChannel: Action? = null
    // screen: docs/screens/youtube-home.screen.md#tv-collections
    private var playbackChannel: ChannelVisit? = null

    private fun clearChannelPages() {
        openingChannel = null
        playbackChannel = null
        channelPage?.dismiss()
        channelPage = null
    }

    private fun returnToChannel() {
        if (!starts.resumed) return
        val visit = playbackChannel ?: return
        clearChannelPages()
        showChannel(visit)
    }

    // screen: docs/screens/youtube-home.screen.md#tv-collections
    private fun channelMenu(index: Int?, state: JSONObject) {
        val origin = when {
            index == null -> null
            index >= 0 -> controlAt(index + tabs)
            else -> videoLayer?.findViewById<TextView>(R.id.videoTitle)
        }
        val originId = if (index == -1) youtubePlaying else origin?.tag as? String
        val source = origin?.text?.takeUnless { originId == state.optJSONObject("featured")?.optString("id") }
        val subtitle = listOfNotNull(source, if (index == null) null else state.opt("published") as? String)
            .joinToString(getString(R.string.metadata_separator))
        showChannel(ChannelVisit(state, subtitle, index == null))
    }

    private fun showChannel(visit: ChannelVisit) {
        val state = visit.state
        val ticket = visit.ticket
        val loading = java.util.concurrent.atomic.AtomicBoolean(true)
        val backdrop = state.opt("backdrop") as? String
        val page = ChannelPage(this, visit, scale, motion, dearrow, { url, limit, publish ->
            artwork.submit {
                if (!loading.get()) return@submit
                val bytes = thumbnail(url) ?: return@submit
                if (!loading.get()) return@submit
                val bitmap = videoBitmap(bytes, limit) ?: return@submit
                val sample = if (url == backdrop) diffuse(bitmap) else null
                runOnUiThread { if (loading.get()) publish(bitmap, sample) }
            }
        }, { kind -> actions.offer(Action(kind, ticket, request, viewerId = owner)) }, ::confirmHistory, { item, row ->
            loading.set(false)
            playbackChannel = visit
            channelPage = null
            dialog = null
            playVideo(-1, queued = item, channel = row)
        })
        channelPage = page
        dialog = page
        page.setOnDismissListener {
            loading.set(false)
            if (dialog === page) dialog = null
            if (channelPage === page) {
                channelPage = null
                if (videoLayer == null && starts.resumed) {
                    if (visit.fromSearch && finder.visible) finder.resume()
                    else {
                        if (videoWindow != null) loadNearby()
                        controlAt(selected)?.requestFocusFromTouch()
                    }
                }
            }
        }
        page.present()
    }

    private fun playlistMenu(index: Int, state: JSONObject) {
        val rows = state.getJSONArray("lists")
        if (rows.length() == 0) { notifyViewer(R.string.yt_no_lists); return }
        val labels = Array(rows.length()) { i ->
            val row = rows.getJSONObject(i)
            val name = row.getString("name")
            if (row.getBoolean("saved")) getString(R.string.yt_list_saved, name) else name
        }
        accountSheet(index, AlertDialog.Builder(this).setTitle(R.string.yt_playlists)
            .choices(labels) { _, position ->
                val item = rows.getJSONObject(position)
                val label = if (item.getBoolean("saved")) R.string.yt_remove_list else R.string.yt_add_list
                accountSheet(index, AlertDialog.Builder(this).setTitle(item.getString("name"))
                    .choices(arrayOf(message(label))) { _, _ -> accountAction(33, index, position) })
            })
    }

    // screen: docs/screens/youtube-home.screen.md#watch-history
    private var managingHistory = false
    private var historyPending: Action? = null
    private var historyPrompt: AlertDialog? = null

    private fun confirmHistory(video: String, title: String) {
        if (owner == 0L || video.isBlank()) return
        if (historyPending != null) return notifyViewer(R.string.yt_check)
        val action = Action(45, -1, request, video, owner)
        val prompt = AlertDialog.Builder(this).setTitle(R.string.yt_history_confirm).setMessage(title)
            .setNegativeButton(R.string.cancel, null)
            .setPositiveButton(R.string.yt_history_remove) { _, _ ->
                if (action.viewerId == owner && action.generation == request && historyPending == null) {
                    notifyViewer(R.string.yt_check)
                    startAccount()
                    historyPending = action
                    actions.offer(action)
                }
            }.show()
        historyPrompt = prompt
        prompt.setOnDismissListener { if (historyPrompt === prompt) historyPrompt = null }
        prompt.getButton(AlertDialog.BUTTON_NEGATIVE).requestFocusFromTouch()
    }

    private fun historyResult(action: Action, result: JSONObject) {
        if (result.optString("removed") != action.term) {
            notifyViewer(if (result.optBoolean("signIn")) R.string.yt_account else R.string.yt_change_failed)
            return
        }
        notifyViewer(R.string.yt_history_removed)
        if (action.generation != request) return
        if (active == 1 && sections[section] == R.string.yt_history && videoLayer == null) {
            openFeed(section, focus = !sidebar.focused, manage = managingHistory)
            return
        }
        if (combined) page?.videos?.optJSONArray("videos")?.let { items ->
            for (index in 0 until items.length()) {
                val item = items.optJSONObject(index) ?: continue
                if (item.optString("id") == action.term) item.remove("watchedPercent")
            }
        }
        videoWindow?.entries?.forEach { if (it.id == action.term) it.video.remove("watchedPercent") }
        for (card in videoWindow?.mounted?.values ?: controls) {
            if (card.tag != action.term) continue
            val overlay = card.getTag(R.id.duration_label) as? VideoOverlay ?: continue
            card.setTag(R.id.duration_label, overlay.copy(watched = 0))
            (card.compoundDrawables[1] as? TileArt)?.watched(0)
        }
        if (active == 0) feature()
    }

    private fun showActions(index: Int, state: JSONObject) {
        val card = if (index >= 0) controlAt(index + tabs) ?: return else null
        val liked = state.getBoolean("liked")
        val disliked = state.getBoolean("disliked")
        val labels = buildList {
            if (index >= 0) add(R.string.play)
            add(if (liked) R.string.yt_unlike else R.string.yt_like)
            add(if (disliked) R.string.yt_undislike else R.string.yt_dislike)
            add(R.string.yt_later)
            add(R.string.comments)
            add(R.string.yt_channel)
            add(R.string.yt_playlists)
            if (index >= 0 && (sections[section] == R.string.yt_history ||
                    (card?.getTag(R.id.duration_label) as? VideoOverlay)?.live == false))
                add(R.string.yt_history_remove)
        }
        val title = card?.text ?: message(R.string.youtube)
        accountSheet(index, AlertDialog.Builder(this).setTitle(title)
            .choices(labels.map { message(it) }.toTypedArray()) { _, choice ->
                when (labels[choice]) {
                    R.string.play -> playVideo(index)
                    R.string.yt_history_remove -> (controlAt(index + tabs)?.tag as? String)?.let {
                        confirmHistory(it, title.toString())
                    }
                    R.string.comments -> {
                        val id = if (index < 0) youtubePlaying else controlAt(index + tabs)?.tag as? String
                        id?.let { discussion.open(it, scale = scale, motion = motion) }
                    }
                    R.string.yt_channel -> accountAction(29, index)
                    R.string.yt_playlists -> accountAction(32, index)
                    R.string.yt_later -> accountAction(8, index)
                    R.string.yt_like -> accountAction(2, index)
                    R.string.yt_dislike -> accountAction(4, index)
                    else -> accountAction(3, index)
                }
            })
    }

    // screen: docs/screens/tv-home.screen.md#for-you
    // INV-UI-006: never inflate an entire continuation in one input turn. Keep the account
    // cursor busy until the last frame so two pages cannot interleave their action indices.
    private fun presentVideos(action: Action, result: JSONObject, start: Int) {
        if (action.generation != request || action.viewerId != owner || isDestroyed || !usesShelves) return
        val videos = result.getJSONArray("videos")
        val frame = videoFrame(start, videos.length(), if (action.kind == 0) columns else minOf(2, columns))
        val items = org.json.JSONArray()
        for (index in frame) {
            val item = videos.getJSONObject(index)
            if (item.optBoolean("rowMore")) rowContinuations.add(item.getInt("row"))
            if (action.kind in 39..40) item.put("later", true)
            items.put(item)
        }
        val batch = JSONObject().put("videos", items)
        val initial = action.kind == 0 && start == 0
        if (active == 0) {
            val search = page ?: return
            val extend = !initial && shelves.enabled && boundPage === search && boundVideos === search.videos &&
                (0 until items.length()).none { homeLive?.overlaps(items.getJSONObject(it)) == true }
            if (initial) search.account(batch) else search.append(batch)
            if (extend && !libraryBusy) {
                bindVideos(batch, true)
                boundVideos = search.videos
            } else renderSearch(search)
        } else {
            if (initial) {
                readingFeed = false
                loaded()
            }
            bindVideos(batch, !initial)
        }
        val anchor = waitingRight
        if (anchor != null && anchor.hasFocus() && anchor === controlAt(selected) &&
            hasWindowFocus() && videoLayer == null && !libraryBusy) {
            val right = shelves.move(selected - tabs, KeyEvent.KEYCODE_DPAD_RIGHT)
            if (right != null && right != selected - tabs) send(-4, tabs + right)
        }
        val next = start + items.length()
        if (next < videos.length()) {
            status.postOnAnimation { presentVideos(action, result, next) }
            return
        }
        busy = false
        pagingVideos = false
        when (action.kind) {
            36 -> {
                if (!result.optBoolean("more")) rowContinuations.remove(action.index)
                warmedRows.shown(action.index)
            }
            39, 40 -> laterAvailable = result.optBoolean("more")
            // The running time shelves own no cursor and leave the feed's untouched.
            56 -> Unit
            else -> {
                moreAvailable = result.optBoolean("more")
                warmedPage = false
            }
        }
        val following = readContext(action.kind)
        recheckEdge()
        fillPreview(selected - tabs)
        // spec: docs/specs/tv-prefetch.spec.md#handover
        // A queued context read would end a prefetch started here, so the last read of the chain starts it.
        if (!following && selected >= tabs) prefetchPages(selected - tabs)
        refreshVideoSteps()
    }

    // screen: docs/screens/youtube-home.screen.md#tv-collections
    /** Queue the context read that follows this one. False when the chain has ended. */
    private fun readContext(finished: Int): Boolean {
        val next = contextReadAfter(finished, active, section, visibleCategories.any { it.key == "later" }) ?: return false
        submit(next, 0)
        return true
    }

    private fun recheckEdge() {
        if (!busy) waitingRight = null
        val pending = pendingEdge ?: return
        pendingEdge = null
        if (videoLayer != null && reportingProvider == "youtube" && playbackIndex >= 0 &&
            controlAt(playbackIndex + tabs) === pending) pageNear(playbackIndex, playing = true)
        else if (pending.hasFocus()) pageNear(selected - tabs)
        else if (pending.isInTouchMode) pageNear(videoWindow?.indexOf(pending) ?: (controls.indexOf(pending) - tabs))
    }

    private val dearrow get() = preferences?.optBoolean("dearrow") == true

    // screen: docs/screens/youtube-home.screen.md#tv-collections
    private var videoWindow: VideoWindow? = null
    private val controlCount get() = controls.size + (videoWindow?.entries?.size ?: 0)
    private fun controlAt(index: Int): Button? = controls.getOrNull(index) ?: videoWindow?.mounted?.get(index - tabs)
    private val selectedButton get() = checkNotNull(controlAt(selected))

    private fun releaseVideo(card: YouTubeCard) {
        if (hoverTarget === card) {
            card.removeCallbacks(previewHover)
            hoverTarget = null
        }
        if (pendingEdge === card) pendingEdge = null
        if (waitingRight === card) waitingRight = null
        pictured.remove(card)
        (card.getTag(R.id.feature_art) as? ArtworkRequest)?.cancelled = true
        card.setTag(R.id.feature_art, null)
        card.setTag(R.id.community_frame, null)
        card.setCompoundDrawables(null, null, null, null)
        card.isSelected = false
        card.isPressed = false
    }

    private fun remountVideos(grid: GridLayout) {
        val window = videoWindow ?: return
        window.reset()
        if (usesShelves) appendShelves(grid, window.entries)
        loadNearby()
    }

    private fun appendShelves(grid: GridLayout, entries: List<VideoWindow.Entry>) {
        if (entries.isEmpty()) return
        configureShelves()
        shelves.append(grid, emptyList(), scale, motion, sidebar.visible, ::browseViewport, entries.map { requireNotNull(it.shelf) })
        status.text = if (sidebar.visible) videoWindow?.entries?.getOrNull(shelves.lead)?.shelf?.title.orEmpty().ifBlank { message(R.string.youtube) } else ""
    }

    private fun videoShelf(video: JSONObject): Shelf {
        val row = video.optInt("row", -1)
        return when {
            video.optBoolean("later") -> Shelf("later", message(R.string.yt_later))
            video.optString("length") in lengthShelves ->
                Shelf(LENGTH_SHELF + video.getString("length"), message(lengthShelves.getValue(video.getString("length"))))
            row >= 0 -> Shelf("yt:$row", (video.opt("shelf") as? String)?.takeIf { it.isNotBlank() }
                ?: message(R.string.youtube), video.optBoolean("horizontal", true))
            else -> Shelf("videos", message(R.string.youtube), false)
        }
    }

    private fun bindVideo(grid: GridLayout, entry: VideoWindow.Entry, index: Int, recycled: YouTubeCard?): YouTubeCard {
        val button = recycled ?: layoutInflater.inflate(R.layout.youtube_card, grid, false) as YouTubeCard
        val video = entry.video
        val live = video.optBoolean("live")
        val sameLayout = recycled != null && (recycled.labels == null) == live
        val title = entry.title(dearrow)
        button.text = if (active == 3) {
            button.maxLines = 3
            message(R.string.youtube) + "\n" + title
        } else title
        button.tag = video.getString("id")
        button.setTag(R.id.browse_shelf, entry.shelf)
        button.setTag(R.id.kicker, video.opt("channel") as? String)
        val labels = video.recordingLabels()
        button.labels = if (live) null else labels
        button.requestedCredit = entry.creditRequested
        button.setTag(R.id.videoMeta, playbackMetadata(video))
        val clock = videoClock(video)
        val progress = if (live) 0 else video.optInt("watchedPercent").takeIf { it in 1..100 } ?: 0
        button.setTag(R.id.duration_label, VideoOverlay(clock, live, progress))
        button.describe(button.text, clock)
        button.setTag(R.id.byline, labels.byline(getString(R.string.metadata_separator), video.opt("duration") as? String))
        button.setOnClickListener { send(-1, index) }
        if (sameLayout) reserveArtwork(grid, button)
        else addCard(grid, button, attach = active != 0 && active != 1 && entry.shelf == null)
        button.setTag(R.id.thumbnail_address, video.optString("image", ""))
        return button
    }

    private fun bindVideos(result: JSONObject, append: Boolean) {
        val videos = result.getJSONArray("videos")
        val grid = findViewById<GridLayout>(R.id.grid)
        if (!append) community.clear()
        val entries = List(videos.length()) { index ->
            val video = videos.getJSONObject(index)
            VideoWindow.Entry(video, if (usesShelves) videoShelf(video) else null)
        }
        if (active == 1) {
            val window = videoWindow ?: VideoWindow(grid, shelves, { index, entry, card ->
                bindVideo(grid, entry, index + tabs, card)
            }, ::releaseVideo).also { videoWindow = it }
            window.entries.addAll(entries)
            if (usesShelves) appendShelves(grid, entries)
            loadNearby()
            if (append && shelves.enabled) return
            if (focusFeed) enterFeed()
            else if (videoLayer == null && selected >= tabs && !sidebar.focused) selectedButton.requestFocus()
        } else {
            val offset = controlCount
            val buttons = entries.mapIndexed { index, entry -> bindVideo(grid, entry, offset + index, null) }
            controls = controls + buttons
            if (append && shelves.enabled) {
                shelves.append(grid, buttons, scale, motion, false, ::browseViewport)
                loadNearby()
                return
            }
        }
        status.text = when {
            controlCount == tabs -> message(R.string.yt_empty)
            term.isNotEmpty() -> term
            active == 1 && usesShelves -> status.text
            managingHistory && active == 1 -> message(R.string.yt_history_manage)
            section == 0 -> ""
            else -> message(sections[section])
        }
    }

    // screen: docs/screens/youtube-playback-controls.screen.md
    private external fun streams(requested: String, lookup: String): String
    private external fun previewFrame(requested: String, position: Long, known: Int): ByteArray
    private external fun rendition(requested: String, height: Int, track: Int): String
    private var renditions: RecordingRenditions? = null
    private external fun caption(requested: String, index: Int): ByteArray
    private var recordingCaptions: RecordingCaptions? = null
    private external fun rate(live: Boolean, index: Int): Int
    private external fun transport(key: Int, position: Long, duration: Long, failed: Boolean, overlay: Boolean = false): Long
    private val textWorker = Executors.newSingleThreadExecutor()
    private val resolver = Executors.newSingleThreadExecutor()
    private var videoLayer: View? = null
    private var musicView: NowPlaying? = null
    private val recordingBuffers = RecordingBuffers()
    private var surface: VideoSurface? = null
    @Volatile private var playbackGeneration = 0L
    private var cancelStartup: (() -> Unit)? = null
    private var playbackIndex = 0
    private var streamRetry: JSONObject? = null
    private var retryDirect: (() -> Unit)? = null
    private var playbackState = "opening"
    private var revealUntil = 0L
    private var dragging = false
    private var playerStrip: PlayerStrip? = null
    private var playbackClock: PlaybackClock? = null
    private var showingLiveJump = false
    private var preview: SeekPreview? = null
    private var rating = 0
    private var ratingRequested = false

    // screen: docs/screens/tv-queue.screen.md
    private var choosingForQueue = false
    private var queueTicket = 0L
    private val completion = QueueCompletion()
    private var queueBusy = false
    private var hasPrevious = false
    private var hasNext = false
    private var occurrence = 0L
    private var directVideo: String? = null
    private var watchedEntry = 0L
    private var counted = false
    private var reportingProvider = ""
    private val queueMenu = QueueMenu(this, ::queueArtwork, { scale }, ::confirmHistory) { verb, entry, index -> queueAction(verb, entry, index) }

    private fun notifyViewer(text: Int) {
        android.widget.Toast.makeText(this, text, android.widget.Toast.LENGTH_SHORT).show()
    }

    // screen: docs/screens/tv-queue.screen.md#behaviours
    // screen: docs/screens/tv-search.screen.md#behaviours
    private val changing by lazy { findViewById<View>(R.id.changing) }
    private val cancelChange by lazy { findViewById<Button>(R.id.change_cancel) }
    private val showChange = Runnable {
        findViewById<View>(R.id.change_label).visibility = View.VISIBLE
        cancelChange.visibility = View.VISIBLE
        cancelChange.isSelected = true
        cancelChange.requestFocusFromTouch()
    }

    private fun beginChange() {
        if (changing.visibility == View.VISIBLE) return
        findViewById<View>(R.id.change_label).visibility = View.INVISIBLE
        cancelChange.visibility = View.INVISIBLE
        cancelChange.setOnClickListener { stopChange() }
        changing.visibility = View.VISIBLE
        changing.postDelayed(showChange, 220)
    }

    private fun endChange() {
        if (changing.visibility != View.VISIBLE) return
        changing.removeCallbacks(showChange)
        changing.visibility = View.GONE
        controlAt(selected)?.requestFocus()
    }

    private fun stopChange() {
        if (queueBusy) cancelQueue()
        starts.invalidate()
        libraryBusy = false
        endChange()
        restoreAfterQueue()
        if (combined && channelPage == null) page?.let { renderSearch(it) }
    }

    private fun restoreAfterQueue() {
        if (!starts.resumed || videoLayer != null || queueBusy || queueRun != null) return
        if (playbackChannel != null) returnToChannel()
        else if (videoWindow != null) loadNearby()
    }

    private fun cancelQueue() {
        cancelPress()
        queueTicket++
        queueRun = null
        completion.clear()
        queueBusy = false
        queueMenu.dismiss()
    }

    // screen: docs/screens/tv-queue.screen.md#view
    private fun queueArtwork(entry: Long, image: android.widget.ImageView) = resolveThumbnail(entry, image, true)

    private fun resolveThumbnail(entry: Long, image: android.widget.ImageView, retry: Boolean) {
        image.clipToOutline = true
        val viewerId = owner
        val binding = Any()
        image.tag = binding
        image.setImageResource(R.drawable.artwork_waiting)
        fun current() = !isDestroyed && owner == viewerId && image.tag === binding && image.isAttachedToWindow
        val payload = JSONObject().put("action", "queue").put("verb", "artwork")
            .put("owner", viewerId).put("entry", entry).put("term", "")
        image.post {
            if (!current()) return@post
            libraryThread.execute {
                val plan = JSONObject(library(filesDir.absolutePath, "", payload.toString()))
                runOnUiThread {
                    if (!current()) return@runOnUiThread
                    val url = plan.opt("image") as? String
                    artwork.execute {
                        val bitmap = if (url == null) {
                            loadCardImage(plan) { !isDestroyed }?.let {
                                if (plan.optBoolean("music")) framedVideo(it) else homeThumbnail(it)
                            }
                        } else thumbnail(url)?.let { videoBitmap(it, 320) }?.let(::framedVideo)
                        runOnUiThread {
                            if (current()) {
                                if (bitmap != null) image.setImageBitmap(bitmap)
                                else if (retry) image.postDelayed({
                                    if (current()) resolveThumbnail(entry, image, false)
                                }, 650)
                            }
                        }
                    }
                }
            }
        }
    }

    private fun showQueue() {
        if (owner == 0L) profilePicker(forQueue = true) else queueAction("list")
    }

    private fun addToQueue(index: Int) {
        videoWindow?.entries?.getOrNull(index)?.let { entry ->
            if (owner != 0L && !libraryBusy) queueAction("add", index = index, data = JSONObject()
                .put("provider", "youtube").put("video", entry.id).put("title", entry.title(dearrow)))
            return
        }
        val card = controlAt(index + tabs) ?: return
        if (card.tag is HomeAction || card.id == R.id.more || owner == 0L || active == 5 || libraryBusy) return
        val video = card.tag as? String
        val choices = if (combined) rendered.getOrNull(index) else null
        fun append(source: SearchChoice) {
            val data = JSONObject().put("provider", source.provider)
            if (combined) data.put("query", page?.ticket)
            if (video != null) data.put("video", video).put("title", card.text.toString().removePrefix(message(R.string.youtube) + "\n"))
            queueAction("add", index = source.index, data = data)
        }
        when {
            video != null -> append(SearchChoice("youtube", index))
            choices == null -> append(SearchChoice(provider, index))
            videoLayer != null -> choices.firstOrNull { it.provider == reportingProvider }?.let { append(it) }
            catalog != null || choices.size == 1 -> append(choices.first())
            else -> dialog = AlertDialog.Builder(this).setTitle(R.string.queue_add)
                .choices(choices.map { sourceName(it) }.toTypedArray()) { _, i -> append(choices[i]) }.show()
        }
    }

    // screen: docs/screens/tv-queue.screen.md#behaviours
    private fun queueAction(verb: String, entry: Long = 0, index: Int = 0, data: JSONObject = JSONObject(),
                            shelfRemoval: Boolean = false, watched: Boolean = false) {
        if (queueBusy || owner == 0L || isDestroyed) return
        val starting = verb in listOf("play", "next", "previous", "failed", "resolve")
        val layer = videoLayer
        val shelf = choicesSheet.takeIf { shelfRemoval }
        if (starting) {
            beginChange()
            if (queueRun == null) queueRun = QueueRun(continuation())
            closeVideo(keepQueue = true)
            queueMenu.dismiss()
        }
        queueBusy = true
        val identity = owner
        val ticket = ++queueTicket
        val payload = data.put("action", "queue").put("owner", identity).put("term", "")
            .put("verb", verb).put("entry", entry).put("index", index)
            .put("session", java.util.UUID.randomUUID().toString()).toString()
        libraryThread.execute {
            val result = JSONObject(library(filesDir.absolutePath, "", payload))
            runOnUiThread {
                if (ticket != queueTicket || identity != owner || isDestroyed) return@runOnUiThread
                if (result.optString("kind") == "waiting") {
                    changing.postDelayed({
                        if (ticket == queueTicket && identity == owner && !isDestroyed) {
                            queueBusy = false
                            queueAction("resolve", result.getLong("entry"))
                        }
                    }, 120L)
                    return@runOnUiThread
                }
                queueBusy = false
                if (starting && result.optString("kind") != "unavailable") endChange()
                when (result.optString("kind")) {
                    "added" -> {
                        videoLayer?.let { if (occurrence == 0L) loadSteps(it) else refreshQueueSteps(it) }
                        notifyViewer(R.string.queue_added)
                    }
                    "notPlayable" -> notifyViewer(R.string.queue_not_playable)
                    "edited" -> {
                        if (verb == "remove" && layer != null && layer === videoLayer) {
                            if (entry == watchedEntry) {
                                counted = true
                                watchedEntry = 0L
                            }
                            if (entry == occurrence) {
                                occurrence = 0L
                                completion.clear()
                            }
                            if (occurrence == 0L) loadSteps(layer) else refreshQueueSteps(layer)
                        }
                        when {
                            shelfRemoval -> {
                                if (layer === videoLayer && shelf === choicesSheet && shelf?.isShowing == true) {
                                    shelf.dismiss()
                                    showPlaybackChoices()
                                } else shelfFocus = null
                            }
                            !watched || queueMenu.visible -> showQueue()
                        }
                    }
                    "queue" -> {
                        val rows = result.getJSONArray("rows")
                        if (occurrence != 0L) {
                            if (result.optLong("current") != occurrence) {
                                occurrence = 0L
                                completion.clear()
                            }
                            hasPrevious = result.optBoolean("previous")
                            hasNext = result.optBoolean("next") || queueRun?.resume != null
                            videoLayer?.let(::renderPlayback)
                        }
                        if (occurrence == 0L) videoLayer?.let(::loadSteps)
                        queueMenu.show(rows, dearrow)
                    }
                    "play" -> playVideo(-1, local = result)
                    "queued" -> playVideo(-1, queued = result)
                    "unavailable" -> {
                        notifyViewer(R.string.queue_skipped)
                        queueAction("failed", result.getLong("entry"))
                    }
                    "boundary" -> {
                        if (!result.isNull("entry")) {
                            queueAction("play", result.getLong("entry"))
                            return@runOnUiThread
                        }
                        val resume = queueRun?.resume
                        queueRun = null
                        if (resume != null && verb != "previous") resume()
                        else if (verb != "failed") notifyViewer(R.string.queue_boundary)
                    }
                    else -> {
                        if (shelfRemoval) shelfFocus = null
                        if (starting) queueRun = null
                        if (watched && layer === videoLayer) {
                            // Do not retry a failed durable write on every player tick.
                            counted = true
                            watchedEntry = 0L
                        }
                        notifyViewer(R.string.storage_error)
                    }
                }
                if (starting) restoreAfterQueue()
                finishQueueItem()
                if (occurrence == 0L && shouldAdvance(playbackState, queueRun)) videoLayer?.let(::finishDirect)
            }
        }
    }

    // screen: docs/screens/youtube-playback-controls.screen.md#android-tv
    private var channelRow = emptyList<JSONObject>()
    private var channelIndex = -1
    private var directSteps: DirectSteps? = null
    private var queueRun: QueueRun? = null

    // screen: docs/screens/tv-queue.screen.md#behaviours
    private fun continuation(): (() -> Unit)? {
        if (videoLayer == null) return null
        shuffleOrder?.let { order ->
            val next = order.step(true) ?: return null
            return { openShuffled(next) }
        }
        if (reportingProvider == "youtube") {
            val target = videoNeighbor(true) ?: return null
            val uploads = channelRow
            if (channelIndex >= 0) return { playVideo(-1, queued = uploads[target], channel = uploads) }
            videoWindow?.let { feed ->
                return { if (videoWindow === feed) playShelfVideo(target) }
            }
            val card = controls.getOrNull(target + tabs) ?: return null
            val video = card.tag
            return {
                if (controls.getOrNull(target + tabs) === card && card.tag == video) playShelfVideo(target)
            }
        }
        val session = timeline ?: return null
        if (directSteps?.next != true) return null
        return { resumeLibrary(session) }
    }

    private fun playShelfVideo(target: Int) {
        // Playback advances independently of the original browsing selection.
        playVideo(target)
    }

    // spec: docs/specs/tv-library.spec.md#queue
    private fun resumeLibrary(session: String) {
        val profile = owner
        val next = java.util.UUID.randomUUID().toString()
        val ticket = ++queueTicket
        queueBusy = true
        beginChange()
        val payload = JSONObject().put("action", "neighbors").put("owner", profile).put("term", "")
            .put("session", session).put("verb", "resume").put("next", next).toString()
        libraryThread.execute {
            val plan = JSONObject(library(filesDir.absolutePath, "", payload))
            runOnUiThread {
                if (ticket != queueTicket || owner != profile || !starts.resumed) {
                    if (plan.optString("kind") == "play") retireSession(profile, next)
                    return@runOnUiThread
                }
                queueBusy = false
                endChange()
                if (plan.optString("kind") == "play") playVideo(-1, local = plan)
                else notifyViewer(R.string.library_error)
            }
        }
    }

    private fun retireSession(profile: Long, session: String) {
        val retire = JSONObject().put("action", "retire").put("owner", profile)
            .put("term", "").put("session", session).toString()
        libraryThread.execute { library(filesDir.absolutePath, "", retire) }
    }

    private fun refreshQueueSteps(layer: View) {
        val profile = owner
        val entry = occurrence
        val payload = JSONObject().put("action", "queue").put("owner", profile)
            .put("term", "").put("verb", "list").toString()
        libraryThread.execute {
            val rows = JSONObject(library(filesDir.absolutePath, "", payload))
            runOnUiThread {
                if (videoLayer !== layer || occurrence != entry || rows.optLong("current") != entry) return@runOnUiThread
                hasPrevious = rows.optBoolean("previous")
                hasNext = rows.optBoolean("next") || queueRun?.resume != null
                renderPlayback(layer)
            }
        }
    }
    private var shuffleOrder: CatalogShuffle? = null
    private var stepRevision = 0L
    private var stepping = false

    private fun videoNeighbor(forward: Boolean): Int? {
        if (channelIndex >= 0) return shelfNeighbor(channelIndex, channelRow.size, forward,
            { null }, { channelRow[it].optString("video") })
        videoWindow?.let { feed ->
            return shelfNeighbor(playbackIndex, feed.entries.size, forward,
                { feed.entries[it].shelf?.key }, { feed.entries[it].id })
        }
        return shelfNeighbor(playbackIndex, controls.size - tabs, forward,
            { (controls[it + tabs].getTag(R.id.browse_shelf) as? Shelf)?.key },
            { controls[it + tabs].tag as? String })
    }

    private fun refreshVideoSteps() {
        if (reportingProvider == "youtube" && queueRun == null && directSteps?.let { it.entry == null } == true) {
            videoLayer?.let { publishSteps(it, youtubeSteps()) }
        }
    }

    private fun youtubeSteps() = DirectSteps(previous = videoNeighbor(false) != null, next = videoNeighbor(true) != null)

    private fun publishSteps(layer: View, steps: DirectSteps) {
        if (videoLayer !== layer || occurrence != 0L) return
        directSteps = steps
        hasNext = steps.available(true)
        hasPrevious = steps.available(false)
        if (shouldAdvance(playbackState, queueRun)) finishDirect(layer) else renderPlayback(layer)
    }

    // spec: docs/specs/tv-library.spec.md#queue
    private fun loadSteps(layer: View) {
        if (occurrence != 0L || stepping) return
        val run = queueRun
        val shuffle = shuffleOrder
        val youtube = reportingProvider == "youtube"
        val standalone = musicView != null || reportingProvider == "twitch"
        val video = directVideo
        val skipMatch = counted || run != null
        val revision = ++stepRevision
        val profile = owner
        val session = timeline
        directSteps = null
        hasNext = false
        hasPrevious = false
        libraryThread.execute {
            fun read(action: String, verb: String): JSONObject {
                val payload = JSONObject().put("owner", profile).put("term", "").put("action", action)
                    .put("verb", verb).put("session", session).put("video", video).put("counted", skipMatch)
                return JSONObject(library(filesDir.absolutePath, "", payload.toString()))
            }
            if (run != null) {
                val rows = read("queue", "list").optJSONArray("rows")
                val order = upcoming(queuePicks(rows, false), 0L, removed = true)
                val next = order.next?.let { order.items[it].entry }
                runOnUiThread {
                    if (videoLayer === layer && revision == stepRevision && owner == profile) {
                        publishSteps(layer, run.steps(next))
                    }
                }
                return@execute
            }
            val head = if (profile == 0L) null else read("queue", "head")
            val entry = head?.takeUnless { it.isNull("entry") }?.getLong("entry")
            val steps = when {
                head != null && head.optString("kind") != "head" -> DirectSteps()
                shuffle != null -> shuffle.steps.copy(entry = entry)
                standalone -> DirectSteps(entry = entry)
                youtube -> null
                else -> read("neighbors", "list").let {
                    DirectSteps(entry, it.optBoolean("previous"), it.optBoolean("next"))
                }
            }
            runOnUiThread {
                if (videoLayer !== layer || revision != stepRevision || owner != profile) return@runOnUiThread
                if (!counted) watchedEntry = head?.optLong("matching") ?: 0L
                if (steps == null && playbackIndex >= 0) pageNear(playbackIndex, playing = true)
                publishSteps(layer, steps ?: youtubeSteps().copy(entry = entry))
            }
        }
    }

    private fun finishDirect(layer: View) {
        if (videoLayer !== layer || !shouldAdvance(playbackState, queueRun) || occurrence != 0L || stepping) return
        if (!queueBusy && directSteps != null && watchedEntry != 0L) {
            return queueAction("remove", watchedEntry, watched = true)
        }
        val waiting = reportingProvider == "youtube" && playbackIndex >= 0 && pagingVideos
        when (directCompletion(directSteps, queueBusy, waiting)) {
            CompletionAction.WAIT -> return
            CompletionAction.NEXT -> { queueMenu.dismiss(); stepVideo(true) }
            CompletionAction.CLOSE -> { queueMenu.dismiss(); closeVideo() }
        }
    }

    private fun stepVideo(forward: Boolean) {
        val layer = videoLayer ?: return
        if (queueBusy || stepping || !starts.resumed) return
        val verb = if (forward) "next" else "previous"
        if (occurrence != 0L) return queueAction(verb, occurrence)
        val steps = directSteps ?: return
        if (!steps.available(forward)) return
        steps.entry?.let { return queueAction("play", it) }
        queueRun?.let { run ->
            closeVideo(replacing = run.resume != null && playbackChannel != null)
            run.resume?.invoke()
            return
        }
        shuffleOrder?.let { order ->
            val target = order.step(forward) ?: return
            closeVideo()
            return openShuffled(target)
        }
        if (reportingProvider == "youtube") {
            val target = videoNeighbor(forward) ?: return closeVideo()
            if (channelIndex >= 0) return playVideo(-1, queued = channelRow[target], channel = channelRow)
            return playShelfVideo(target)
        }
        val session = timeline ?: return
        val profile = owner
        val next = java.util.UUID.randomUUID().toString()
        val payload = JSONObject().put("action", "neighbors").put("owner", profile).put("term", "")
            .put("session", session).put("verb", verb).put("next", next)
            .put("position", surface?.positionMs).put("duration", surface?.durationMs).toString()
        stepping = true
        reveal()
        libraryThread.execute {
            val plan = JSONObject(library(filesDir.absolutePath, "", payload))
            runOnUiThread {
                if (videoLayer !== layer || timeline != session || !starts.resumed) {
                    if (plan.optString("kind") == "play") {
                        retireSession(profile, next)
                    }
                    return@runOnUiThread
                }
                stepping = false
                if (plan.optString("kind") == "play") playVideo(-1, local = plan)
                else {
                    notifyViewer(R.string.library_error)
                    if (playbackState == "ended") closeVideo() else renderPlayback(layer)
                }
            }
        }
    }

    private fun finishQueueItem() {
        val verb = completion.take(occurrence, playbackState, queueBusy) ?: return
        if (verb == "next" && !counted) {
            completion.record(occurrence, playbackState)
            return queueAction("remove", occurrence, watched = true)
        }
        if (verb == "failed") notifyViewer(R.string.queue_skipped)
        queueAction(verb, occurrence)
    }

    private fun playerEvent(layer: View, state: String) {
        playbackState = state
        val quietSeek = sponsorSeek.onState(state)
        if (state == "failed" && reportingProvider == "twitch") {
            val stream = streamRetry
            if (stream != null) {
                layer.post {
                    if (videoLayer === layer && playbackState == "failed") {
                        closeVideo()
                        twitchUnavailable(stream)
                    }
                }
                return
            }
        }
        val entry = occurrence
        if (entry != 0L && (state == "ended" || state == "failed")) {
            completion.record(entry, state)
            layer.post { if (videoLayer === layer) finishQueueItem() }
        } else if (shouldAdvance(state, queueRun)) {
            if (state == "failed") notifyViewer(R.string.queue_skipped)
            layer.post { finishDirect(layer) }
        }
        else if (quietSeek || dismissedTransport && state != "failed") renderPlayback(layer)
        else reveal()
    }

    // spec: docs/specs/android-video.spec.md#remembered-playback-choices
    private var playbackPreferences: PlaybackPreferences? = null

    private fun playVideo(index: Int, local: JSONObject? = null, queued: JSONObject? = null, prior: SourceTracks? = null,
                          channel: List<JSONObject> = emptyList(), shuffle: CatalogShuffle? = null) {
        if (!starts.resumed) return
        val item = if (index >= 0) controlAt(index + tabs) else null
        val entry = videoWindow?.entries?.getOrNull(index)
        val twitch = queued?.takeIf { it.optString("source") == "twitch" }
        val youtube = local == null && twitch == null
        val id = twitch?.getString("channel") ?: queued?.getString("video") ?: entry?.id ?: (item?.tag as? String) ?: if (local != null) "" else return
        closeVideo(keepQueue = (queued ?: local)?.optLong("entry")?.let { it != 0L } == true, replacing = true)
        counted = false
        shuffleOrder = shuffle
        occurrence = (queued ?: local)?.optLong("entry") ?: 0L
        watchedEntry = occurrence
        directVideo = id.takeIf { youtube && occurrence == 0L }
        hasPrevious = (queued ?: local)?.optBoolean("previous") == true
        hasNext = (queued ?: local)?.optBoolean("next") == true || queueRun?.resume != null
        reportingProvider = local?.optString("provider", provider) ?: if (twitch != null) "twitch" else "youtube"
        val scope = playbackScope(owner, youtube, local?.optString("playbackScope"))
        val ticket = ++playbackGeneration
        val session = if (youtube && signedIn) java.util.UUID.randomUUID().toString() else null
        if (local != null) timeline = local.getString("session")
        else if (session != null) {
            startAccount()
            youtubePlaying = id
            timeline = session
        }
        fixedRate = false
        playbackIndex = index
        streamRetry = queued.takeIf { active == 7 || (active == 0 && occurrence == 0L) }
        playbackState = "opening"
        val layer = layoutInflater.inflate(R.layout.playback, findViewById<ViewGroup>(android.R.id.content), false)
        videoLayer = layer
        if (videoWindow != null) {
            val grid = findViewById<GridLayout>(R.id.grid)
            for (card in pictured) {
                (card.getTag(R.id.feature_art) as? ArtworkRequest)?.cancelled = true
                card.setTag(R.id.feature_art, null)
                card.setTag(R.id.community_frame, null)
                reserveArtwork(grid, card)
            }
            pictured.clear()
        }
        findViewById<View>(R.id.home_root).alpha = 0f
        finder.cover(true)
        refreshBackdrops()
        channelRow = channel
        channelIndex = channel.indexOf(queued)
        addContentView(layer, ViewGroup.LayoutParams(-1, -1))
        layer.keepScreenOn = true
        val text = layer.findViewById<androidx.media3.ui.SubtitleView>(R.id.captions)
        subtitleLook = SubtitleLook.from(preferences)
        layer.addOnLayoutChangeListener { _, _, top, _, bottom, _, oldTop, _, oldBottom ->
            val height = bottom - top
            if (height != oldBottom - oldTop) {
                val margin = (text.layoutParams as android.widget.FrameLayout.LayoutParams).topMargin
                text.wear(subtitleLook, height, margin)
            }
        }
        playerStrip = PlayerStrip(layer, ::playbackAction, ::reveal, this.scale, glass)
        val heading = layer.findViewById<TitleHeadline>(R.id.videoTitle)
        heading.text = local?.getString("title") ?: queued?.recordingTitle(youtube && dearrow) ?: entry?.title(dearrow) ?: item?.text
        val recording = if (youtube && queued?.optString("source") != "youtube" && queued?.optBoolean("live") != true)
            (item as? YouTubeCard)?.labels ?: queued?.recordingLabels() ?: entry?.video?.takeUnless { it.optBoolean("live") }?.recordingLabels() else null
        if (recording != null && signedIn && (recording.incomplete || recording.views == null)) {
            playingLabels = recording
            scheduleCredits()
        }
        val detail = local?.opt("releaseYear") as? String ?: when {
            twitch != null -> twitchAudience(twitch)
            queued?.optString("source") == "youtube" -> youtubeAudience(queued)
            queued != null -> playbackMetadata(queued).ifBlank {
                controls.firstOrNull { it.tag == id }?.getTag(R.id.videoMeta) as? String
            }
            else -> null
        }
            ?: entry?.video?.let(::playbackMetadata) ?: item?.getTag(R.id.videoMeta) as? String
        layer.findViewById<TextView>(R.id.videoMeta).apply {
            this.text = detail
            visibility = if (detail.isNullOrBlank()) View.GONE else View.VISIBLE
        }
        local?.optJSONObject("artwork")?.let { plan ->
            artwork.execute {
                val logo = loadTitleLogo(plan) ?: return@execute
                runOnUiThread { if (videoLayer === layer) heading.logo = logo }
            }
        }
        if (local?.optBoolean("music") == true) {
            musicView = NowPlaying(layer, motion).also { it.show(local, artwork) }
        }
        playbackClock = PlaybackClock(layer) { surface }
        layer.findViewById<View>(R.id.strip).addOnLayoutChangeListener { strip, _, top, _, bottom, _, oldTop, _, oldBottom ->
            if (videoLayer === layer && bottom - top != oldBottom - oldTop) positionCaptions(layer, strip)
        }
        preview = SeekPreview(layer, { surface }, resolver, if (!youtube) null else { target, known -> previewFrame(id, target, known) }, musicView == null) { value, silent ->
            dragging = value
            playerStrip?.focusBar(value)
            if (!silent) reveal()
        }
        layer.setOnClickListener { control(KeyEvent.KEYCODE_MEDIA_PLAY_PAUSE) }
        reveal()
        if (youtube && preferences?.optBoolean("sponsorblock") == true) community.start(id, layer)
        layer.post(tick)
        // A fresh plan retains the original operation, including the history request and queue occurrence.
        val retries = RecordingRetries()
        fun resolve(replacement: Long?, play: Boolean, broadcast: JSONObject? = null, lookup: String? = null,
                    accountTemporary: Boolean = false) {
            if (ticket != playbackGeneration || videoLayer !== layer) return
            if (session != null && lookup == null) {
                val key = java.util.UUID.randomUUID().toString()
                val reply = CompletableFuture<JSONObject>()
                val timeout = Runnable { reply.complete(JSONObject().put("temporary", true)) }
                cancelStartup = {
                    layer.removeCallbacks(timeout)
                    reply.cancel(false)
                }
                layer.postDelayed(timeout, 5500)
                reply.thenAccept { response ->
                    runOnUiThread {
                        layer.removeCallbacks(timeout)
                        if (videoLayer !== layer) return@runOnUiThread
                        cancelStartup = null
                        resolve(replacement ?: (response.opt("resume") as? Number)?.toLong(), play, lookup = if (response.optBoolean("available")) key else "",
                            accountTemporary = response.optBoolean("temporary"))
                    }
                }
                // Play consumes the prepared plan, so a later focus on this recording prepares it again.
                preparedRecording = null
                actions.offer(Action(28, 0, ticket, historyItem(id, session).put(key).toString(), owner, lookup = reply))
                return
            }
            fun retry(position: Long?, autoplay: Boolean, refused: Boolean = false) {
                val delay = retries.nextDelay(kotlin.random.Random.nextLong(126), refused && !lookup.isNullOrEmpty())
                if (delay == null) {
                    playerEvent(layer, "failed")
                    return
                }
                playerEvent(layer, "opening")
                val publicOnly = retries.publicOnly
                val retryOpen = Runnable {
                    if (videoLayer !== layer) return@Runnable
                    cancelStartup = null
                    resolve(position, autoplay, lookup = if (publicOnly) "" else null)
                }
                cancelStartup = { layer.removeCallbacks(retryOpen) }
                layer.postDelayed(retryOpen, delay)
            }
            resolver.execute {
                if (ticket != playbackGeneration) return@execute
                val remembered = scope?.let {
                    PlaybackPreferences(it, getSharedPreferences("playback_choices", MODE_PRIVATE))
                }
                val result = try {
                    if (twitch == null) local ?: JSONObject(streams(id, lookup.orEmpty())) else broadcast?.takeIf { it.has("video") }
                } catch (_: org.json.JSONException) {
                    null
                }
                if (youtube && result != null && !result.optBoolean("live") && replacement != null) {
                    result.put("position", replacement)
                }
                runOnUiThread {
                    if (videoLayer !== layer || ticket != playbackGeneration) return@runOnUiThread
                    if (youtube && (result?.optBoolean("temporary") == true || result == null && accountTemporary)) {
                        retry(replacement, play)
                        return@runOnUiThread
                    }
                    if (result == null) {
                        playerEvent(layer, "failed")
                        return@runOnUiThread
                    }
                    playbackPreferences = remembered.takeIf { musicView == null }
                    var defaultsPending = musicView == null
                    var qualityPending = prior == null
                    val startPosition = result.optLong("position")
                    val refresh: ((Boolean) -> Unit)? = if (!youtube || result.optBoolean("live")) null
                    else refreshPlan@{ autoplay ->
                        if (videoLayer !== layer || ticket != playbackGeneration) return@refreshPlan
                        recordingCaptions?.choose(0)
                        recordingCaptions = null
                        renditions = null
                        surface?.release()
                        surface = null
                        retry(startPosition, autoplay, refused = true)
                    }
                    val recording = local?.getString("video") ?: id
                    val player = VideoSurface(this, layer.findViewById(R.id.picture), refresh, owner,
                        reportingProvider, recording,
                        alternative = if (reportingProvider == "twitch") twitchAccount::alternative else null) { event ->
                        val state = if (event == "unsupported") "failed" else event
                        if (ticket == playbackGeneration) {
                            if (delivery?.handle(event) == true) return@VideoSurface
                            if (renditions?.handle(state) == true) return@VideoSurface
                            playerEvent(layer, state)
                            if (defaultsPending && state == "ready") {
                                if (local == null && surface?.live == true) {
                                    rememberStream("$reportingProvider:$id")
                                    layer.post(audienceCheck)
                                }
                                if (qualityPending) {
                                    qualityPending = false
                                    if (delivery?.restoreQuality() == true) return@VideoSurface
                                }
                                defaultsPending = false
                                if (prior == null) applyPlaybackDefaults() else surface?.let { prior.restore(it) }
                            }
                        }
                    }
                    player.recordingBuffers = recordingBuffers
                    surface = player
                    val heights = result.optJSONArray("heights")
                    val names = result.optJSONArray("audioNames")
                    if (local == null && heights != null && names != null && result.optInt("selected") > 0 &&
                        (heights.length() > 1 || names.length() > 1)) {
                        renditions = RecordingRenditions(id, player, List(heights.length()) { heights.getInt(it) },
                            List(names.length()) { names.getString(it) }, result.getInt("selected"))
                    }
                    val tracks = result.optJSONArray("captions")
                    if (tracks != null && tracks.length() > 0) {
                        recordingCaptions = RecordingCaptions(layer.findViewById(R.id.captions),
                            resolver, tracks, { index -> caption(id, index) }, ::notifyViewer)
                            .also { it.offsetMs = subtitleOffset }
                    } else player.bindSubtitles(layer.findViewById(R.id.captions))
                    val headers = if (local == null) emptyMap() else mapOf(result.getString("header") to result.getString("value"))
                    if ((reportingProvider == "jellyfin" || reportingProvider == "plex") && local != null && musicView == null) {
                        delivery = LibraryDelivery(player, local.getString("video"), headers, local.getBoolean("expectsAudio"),
                            local.optLong("position"), local.optBoolean("autoplay", true), local.optInt("speed", 100),
                            local.optJSONArray("files") ?: org.json.JSONArray(), prior?.file, local.optJSONArray("versions"))
                    }
                    player.open(result.getString("video"), if (result.isNull("audio")) null else result.getString("audio"),
                        headers, startPosition, if (youtube) result.getString("agent") else null, result.optBoolean("live"))
                    if (!play) player.toggle()
                    if (local != null && local.has("speed")) player.speed(local.getInt("speed") / 100f)
                }
            }
        }
        if (index < 0 && local != null && occurrence == 0L) retryDirect = {
            if (videoLayer === layer && ticket == playbackGeneration && playbackState == "failed") {
                delivery = null
                surface?.release()
                surface = null
                playerEvent(layer, "opening")
                resolve(null, true)
            }
        }
        loadSteps(layer)
        if (twitch == null) resolve(null, local?.optBoolean("autoplay", true) ?: true)
        else twitchAccount.playback(id) { plan ->
            if (ticket == playbackGeneration) resolve(null, true, plan)
        }
    }

    // spec: docs/specs/tv-library.spec.md#jellyfin-video-compatibility
    // spec: docs/specs/tv-library.spec.md#plex-video-compatibility
    private var delivery: LibraryDelivery? = null

    /** Lives only as long as this player. Never publish transport values to views or saved state. */
    private inner class LibraryDelivery(
        private val player: VideoSurface, private val original: String, private val headers: Map<String, String>, private var expectsAudio: Boolean,
        private var position: Long, private var autoplay: Boolean, private var speed: Int,
        private var files: org.json.JSONArray, priorFile: TrackIdentity?, descriptions: org.json.JSONArray?
    ) {
        private val details = List(descriptions?.length() ?: 0) {
            val row = descriptions?.optJSONObject(it)
            FileQuality(row?.optString("detail").orEmpty(), row?.optInt("height")?.takeIf { value -> value > 0 })
        }
        val versions = DirectVersions(details.mapIndexed { index, (detail) ->
            val name = getString(R.string.file_version, index + 1)
            if (detail.isBlank()) name else getString(R.string.setting_summary, name, detail)
        })
        private var commitQuality: (() -> Unit)? = null

        // spec: docs/specs/android-video.spec.md#remembered-playback-choices
        fun restoreQuality(): Boolean {
            val saved = playbackPreferences ?: return false
            val file = saved.file(details)
            val requested = saved.mode()
            if (file != null) selectFile(file, remember = false)
            else if (requested != null && requested in modes) select(requested, remember = false)
            return !ready
        }
        var mode = VideoDelivery.ORIGINAL
            private set
        var ready = false
            private set
        private var previous: VideoDelivery? = null
        private var tracks: SourceTracks? = null
        private var audio: Pair<Int, Int>? = null
        private val remux = RemuxAvailability()
        private var captions = org.json.JSONArray()
        private fun identityAt(index: Int): TrackIdentity {
            val row = files.getJSONObject(index)
            return fileIdentity(row.optString("language"), row.optString("name"),
                row.optBoolean("forced"), row.optBoolean("hearingImpaired"))
        }

        fun currentFile(): TrackIdentity? {
            val index = (recordingCaptions?.selected ?: 0) - 1 - captions.length()
            return index.takeIf { it in 0 until files.length() }?.let(::identityAt)
        }

        private var selectedFile = priorFile?.match(List(files.length(), ::identityAt))
        private var textSelection: Pair<Int, List<String?>>? = null

        private fun rememberText() {
            val sidecar = recordingCaptions
            val chosen = (sidecar?.selected ?: 0) - 1
            selectedFile = (chosen - captions.length()).takeIf { it in 0 until files.length() }
            textSelection = null
            if (selectedFile != null) return
            if (sidecar != null && mode != VideoDelivery.ORIGINAL) {
                textSelection = sidecar.selected - 1 to List(captions.length()) { captions.getJSONObject(it).optString("language") }
            } else if (mode == VideoDelivery.ORIGINAL) {
                val choices = player.choices(C.TRACK_TYPE_TEXT)
                textSelection = choices.indexOfFirst { it.selected } to choices.map { it.format.language }
            }
        }

        private fun restoreText() {
            val view = videoLayer?.findViewById<androidx.media3.ui.SubtitleView>(R.id.captions) ?: return
            val selection = textSelection
            val embedded = mode == VideoDelivery.ORIGINAL
            if (embedded && selection != null) {
                val choices = player.choices(C.TRACK_TYPE_TEXT)
                val index = matchTextOrdinal(selection, choices.map { it.format.language })
                if (index != null) player.choose(C.TRACK_TYPE_TEXT, choices[index])
            }
            val fetch = player.textFetcher() ?: return
            val rows = org.json.JSONArray()
            for (source in listOf(captions, files)) {
                for (i in 0 until source.length()) rows.put(source.getJSONObject(i))
            }
            if (rows.length() == 0) return
            val separate = RecordingCaptions(view, textWorker, rows, { index ->
                val row = rows.getJSONObject(index)
                fetch(row.getString("url"), row.optString("format", "vtt"))
            }, ::notifyViewer, player::cancelText) {
                if (embedded) {
                    player.bindSubtitles(null)
                    player.choose(C.TRACK_TYPE_TEXT, null)
                }
            }
            separate.offsetMs = subtitleOffset
            recordingCaptions = separate
            val file = selectedFile
            if (file != null) separate.choose(captions.length() + file + 1)
            else if (!embedded && selection != null) {
                val languages = List(captions.length()) { captions.getJSONObject(it).optString("language") }
                matchTextOrdinal(selection, languages)?.let { separate.choose(it + 1) }
            }
        }

        fun chooseNative(track: VideoSurface.Choice?): Boolean {
            recordingCaptions?.choose(0)
            player.bindSubtitles(videoLayer?.findViewById(R.id.captions))
            return player.choose(C.TRACK_TYPE_TEXT, track)
        }

        fun label(value: VideoDelivery) = when {
            reportingProvider != "plex" -> value.label
            value == VideoDelivery.AUDIO -> R.string.plex_convert_audio
            value == VideoDelivery.VIDEO -> R.string.plex_convert_video
            else -> value.label
        }

        val modes get() = VideoDelivery.entries.filter {
            it != VideoDelivery.REPACK || remux.available(if (mode == VideoDelivery.ORIGINAL) player.remuxSupported() else null)
        }

        fun selectFile(index: Int, remember: Boolean = true) {
            if (!ready || !versions.canChoose(mode) || index !in details.indices) return
            val save = { playbackPreferences?.saveFile(details[index]); Unit }
            if (versions.selected == index) {
                if (remember) save()
                return
            }
            if (!versions.begin(index)) return
            commitQuality = save.takeIf { remember }
            position = player.positionMs
            autoplay = player.autoplay
            speed = player.ratePercent
            tracks = SourceTracks(player, currentFile())
            textSelection = null
            audio = null
            previous = null
            change(VideoDelivery.ORIGINAL)
        }

        fun select(next: VideoDelivery, remember: Boolean = true) {
            if (!ready || versions.selected != 0) return
            val save = { playbackPreferences?.saveMode(next); Unit }
            if (next == mode) {
                if (remember) save()
                return
            }
            commitQuality = save.takeIf { remember }
            position = player.positionMs
            autoplay = player.autoplay
            speed = player.ratePercent
            if (mode == VideoDelivery.ORIGINAL) {
                tracks = SourceTracks(player)
                val candidates = if (remember) emptyList() else player.choices(C.TRACK_TYPE_AUDIO)
                val preferred = playbackPreferences?.audio(candidates.map { it.identity() })
                audio = player.audioSelection(preferred?.let { candidates[it] })
                remux.observe(player.remuxSupported())
            }
            rememberText()
            previous = mode
            change(next)
        }

        private fun recover(incompatible: Boolean): VideoDelivery? =
            remux.recover(mode, incompatible, ready, previous)

        private fun fileFailure() {
            if (versions.rollback()) change(VideoDelivery.ORIGINAL, rollback = true)
            else {
                player.suspendSource()
                videoLayer?.let { playerEvent(it, "failed") }
            }
        }

        fun handle(event: String): Boolean {
            if (versions.startupFailed(event)) {
                fileFailure()
                return true
            }
            if (event == "ready" && !ready) {
                val hasVideo = player.hasSelected(C.TRACK_TYPE_VIDEO)
                val missingAudio = expectsAudio && !player.hasSelected(C.TRACK_TYPE_AUDIO)
                if (versions.needsAudio(mode, hasVideo, missingAudio)) {
                    change(VideoDelivery.AUDIO)
                    return true
                }
                if (!hasVideo || missingAudio) {
                    if (versions.pending != null) {
                        fileFailure()
                        return true
                    }
                    val retry = recover(true)
                    if (retry != null) change(retry, rollback = previous != null)
                    else {
                        player.suspendSource()
                        videoLayer?.let { playerEvent(it, "failed") }
                    }
                    return true
                }
                ready = true
                if (mode == VideoDelivery.ORIGINAL) tracks?.restore(player, includeText = versions.pending != null)
                versions.commit()
                commitQuality?.invoke()
                commitQuality = null
                restoreText()
            }
            if (event != "failed" && event != "unsupported") return false
            val next = recover(event == "unsupported") ?: return false
            change(next, rollback = previous != null)
            return true
        }

        private fun change(next: VideoDelivery, rollback: Boolean = false) {
            if (rollback) commitQuality = null
            val layer = videoLayer ?: return
            val session = timeline ?: return
            ready = false
            recordingCaptions?.choose(0)
            recordingCaptions = null
            player.bindSubtitles(if (next == VideoDelivery.ORIGINAL) layer.findViewById(R.id.captions) else null)
            player.suspendSource()
            val payload = JSONObject().put("action", "delivery").put("owner", owner).put("term", "")
                .put("session", session).put("mode", next.wire).put("job", java.util.UUID.randomUUID().toString())
            val file = versions.pending.takeIf { next == VideoDelivery.ORIGINAL }
            if (file != null) payload.put("mode", "version").put("version", file)
            audio?.let { (index, count) -> payload.put("audio", org.json.JSONArray().put(index).put(count)) }
            if (lastTransport.isNotEmpty()) payload.put("position", position)
            lastTransport = ""
            mode = next
            playbackState = "opening"
            reveal()
            notifyViewer(if (rollback) R.string.delivery_retry else if (file != null) R.string.quality_loading else label(next))
            libraryThread.execute {
                val plan = JSONObject(library(filesDir.absolutePath, "", payload.toString()))
                runOnUiThread {
                    if (delivery !== this || timeline != session || videoLayer !== layer) return@runOnUiThread
                    if (plan.optString("kind") != "delivery") {
                        if (versions.pending != null) {
                            fileFailure()
                            return@runOnUiThread
                        }
                        val fallback = recover(plan.optString("kind") == "incompatible")
                        if (fallback != null) change(fallback, rollback = previous != null)
                        else playerEvent(layer, "failed")
                        return@runOnUiThread
                    }
                    captions = plan.optJSONArray("captions") ?: org.json.JSONArray()
                    if (file != null) {
                        files = plan.getJSONArray("files")
                        expectsAudio = plan.getBoolean("expectsAudio")
                        selectedFile = tracks?.file?.match(List(files.length(), ::identityAt))
                    }
                    val url = if (file == null && next == VideoDelivery.ORIGINAL) original else plan.getString("video")
                    player.open(url, null, headers, position)
                    if (!autoplay) player.toggle()
                    player.speed(speed / 100f)
                }
            }
        }
    }

    // spec: docs/specs/android-video.spec.md#transport
    private inner class RecordingRenditions(
        private val video: String, private val player: VideoSurface,
        val heights: List<Int>, val names: List<String>, initialHeight: Int
    ) {
        private var selection = RecordingSelection(initialHeight)
        val index get() = heights.indexOf(selection.height)
        val audioIndex get() = selection.audio
        private var pending: RecordingSelection? = null
        private var restore: (() -> Unit)? = null
        private var commitSelection: (() -> Unit)? = null

        fun chooseAudio(index: Int) = select(audio = index) {
            playbackPreferences?.saveRecordingAudio(names[index])
        }

        fun chooseHeight(height: Int) = select(height = height) { playbackPreferences?.height = height }

        fun restoreChoices(saved: PlaybackPreferences) {
            select(saved.height?.takeIf { it in heights } ?: selection.height,
                saved.recordingAudio(names) ?: selection.audio)
        }

        private fun select(height: Int = selection.height, audio: Int = selection.audio, commit: (() -> Unit)? = null) {
            val target = RecordingSelection(height, audio)
            if (pending != null || playbackState != "ready" || !target.valid(heights, names.size)) return
            if (target == selection) {
                commit?.invoke()
                return
            }
            pending = target
            commitSelection = commit
            notifyViewer(if (audio != audioIndex) R.string.audio_loading else R.string.quality_loading)
            resolver.execute {
                val next = rendition(video, target.height, target.audio)
                runOnUiThread {
                    if (renditions !== this || pending != target) return@runOnUiThread
                    if (next.isEmpty() || playbackState != "ready") {
                        pending = null
                        commitSelection = null
                        notifyViewer(R.string.track_failed)
                        return@runOnUiThread
                    }
                    val position = player.positionMs
                    val autoplay = player.autoplay
                    val speed = player.ratePercent
                    fun open(pair: JSONObject) {
                        player.open(pair.getString("video"), if (pair.isNull("audio")) null else pair.getString("audio"),
                            emptyMap(), position, pair.getString("agent"))
                        if (!autoplay) player.toggle()
                        player.speed(speed / 100f)
                    }
                    val previous = selection
                    restore = {
                        resolver.execute {
                            val old = rendition(video, previous.height, previous.audio)
                            runOnUiThread recover@{
                                if (renditions !== this) return@recover
                                if (old.isEmpty()) videoLayer?.let { playerEvent(it, "failed") }
                                else open(JSONObject(old))
                            }
                        }
                    }
                    open(JSONObject(next))
                }
            }
        }

        fun handle(state: String): Boolean {
            val fallback = restore ?: return false
            if (!recordingDecision(state)) return false
            restore = null
            val target = pending
            pending = null
            val commit = commitSelection
            commitSelection = null
            if (state == "ready" && target != null && player.hasSelected(C.TRACK_TYPE_VIDEO) &&
                player.hasSelected(C.TRACK_TYPE_AUDIO)) {
                selection = target
                commit?.invoke()
                return false
            }
            player.suspendSource()
            notifyViewer(R.string.track_failed)
            fallback()
            return true
        }
    }

    private fun videoChoices(player: VideoSurface) = player.choices(C.TRACK_TYPE_VIDEO)
        .sortedWith(compareByDescending<VideoSurface.Choice> { it.format.frameRate }
            .thenByDescending { it.format.bitrate }).distinctBy { it.format.height }.sortedByDescending { it.format.height }

    // spec: docs/specs/android-video.spec.md#remembered-playback-choices
    private fun applyPlaybackDefaults() {
        val prefs = preferences ?: return
        val player = surface ?: return
        val saved = playbackPreferences
        val speed = saved?.speed ?: prefs.getInt("speed")
        if (!player.live && speed != 100) player.speed(speed / 100f)
        val captions = recordingCaptions
        if (saved != null) {
            val recording = renditions
            if (recording != null) recording.restoreChoices(saved)
            else if (delivery == null) saved.height?.let { height ->
                videoChoices(player).find { it.format.height == height }?.let { player.choose(C.TRACK_TYPE_VIDEO, it) }
            }
            if (recording == null || recording.names.size <= 1) {
                val audio = player.choices(C.TRACK_TYPE_AUDIO)
                saved.audio(audio.map { it.identity() })?.let { player.choose(C.TRACK_TYPE_AUDIO, audio[it]) }
            }
            if (saved.captionsOff) return
            val native = if (captions != null && delivery?.mode != VideoDelivery.ORIGINAL) emptyList()
                else player.choices(C.TRACK_TYPE_TEXT)
            val selected = saved.text(native.map { it.identity() } + captions?.identities.orEmpty())
            if (selected != null) {
                if (selected < native.size) player.choose(C.TRACK_TYPE_TEXT, native[selected])
                else captions?.choose(selected - native.size + 1)
                return
            }
        }
        if (!prefs.getBoolean("captions")) return
        val language = prefs.getString("subtitle_language")
        val device = applicationContext.resources.configuration.locales[0]
        if (captions != null && delivery?.mode != VideoDelivery.ORIGINAL) captions.chooseDefault(language, device)
        else {
            val tracks = player.choices(C.TRACK_TYPE_TEXT)
            val selected = preferredSubtitle(tracks.map { SubtitleLanguage(it.format.language) } + captions?.languages.orEmpty(), language, device) ?: return
            if (selected < tracks.size) player.choose(C.TRACK_TYPE_TEXT, tracks[selected])
            else captions?.choose(selected - tracks.size + 1)
        }
    }

    private fun closeVideo(keepQueue: Boolean = false, replacing: Boolean = false) {
        if (!keepQueue) queueRun = null
        shuffleOrder = null
        playingLabels = null
        playbackPreferences = null
        completion.clear()
        directSteps = null
        stepping = false
        channelRow = emptyList()
        channelIndex = -1
        checking = null
        val layer = videoLayer ?: return
        cancelStartup?.invoke()
        cancelStartup = null
        channelReply = null
        choicesSheet = null
        subtitleSheet = null
        if (libraryBusy) starts.invalidate()
        playerStrip?.dismiss()
        playerStrip = null
        playbackClock?.stop()
        playbackClock = null
        preview?.close()
        preview = null
        rating = 0
        ratingRequested = false
        optionsDialog?.dismiss()
        optionsDialog = null
        discussion.close()
        community.stop()
        reportClock(true)
        if (delivery != null) {
            val retire = JSONObject().put("action", "retire").put("owner", owner)
                .put("term", "").put("session", timeline).toString()
            libraryThread.execute { library(filesDir.absolutePath, "", retire) }
            delivery = null
        }
        recordingCaptions?.choose(0)
        recordingCaptions = null
        subtitleOffset = 0
        renditions = null
        if (reportingProvider == "youtube") resolver.execute { caption("", -1) }
        musicView?.close()
        musicView = null
        timeline = null
        youtubePlaying = null
        streamRetry = null
        retryDirect = null
        accountPending = false
        occurrence = 0L
        watchedEntry = 0L
        directVideo = null
        lastTransport = ""
        playbackGeneration++
        videoLayer = null
        layer.removeCallbacks(audienceCheck)
        layer.removeCallbacks(tick)
        surface?.release()
        surface = null
        dragging = false
        (layer.parent as? ViewGroup)?.removeView(layer)
        if (replacing) return
        findViewById<View>(R.id.home_root).alpha = 1f
        finder.cover(false)
        refreshBackdrops()
        scheduleCredits()
        if (!keepQueue && playbackChannel != null) {
            returnToChannel()
            return
        }
        if (videoWindow != null && starts.resumed && !keepQueue) loadNearby()
        if (active == 7) {
            streamPage.restore()
            if (starts.resumed) checkReturns()
        } else {
            if (finder.visible) finder.resume() else controlAt(selected)?.requestFocus()
            if (starts.resumed) homeLive?.let { checkHomeReturns(it) }
        }
        if (active == 2 && selected >= tabs) {
            presentLibraryTitle()
            alignLibrary()
        }
    }

    // screen: docs/screens/youtube-playback-controls.screen.md#android-tv
    private fun handleMediaKey(event: KeyEvent): Boolean {
        val key = event.keyCode
        val step = key == KeyEvent.KEYCODE_MEDIA_REWIND || key == KeyEvent.KEYCODE_MEDIA_FAST_FORWARD
        if (!step && key !in KeyEvent.KEYCODE_MEDIA_PLAY_PAUSE..KeyEvent.KEYCODE_MEDIA_PREVIOUS &&
            key != KeyEvent.KEYCODE_MEDIA_PLAY && key != KeyEvent.KEYCODE_MEDIA_PAUSE) return false
        if (event.action != KeyEvent.ACTION_DOWN || (!step && event.repeatCount > 0)) return true
        if (key == KeyEvent.KEYCODE_MEDIA_STOP) {
            closeVideo()
            if (combined && channelPage == null) page?.let { renderSearch(it) }
            return true
        }
        val player = surface ?: return true
        if (playbackState == "failed") { reveal(); return true }
        when (key) {
            KeyEvent.KEYCODE_MEDIA_PLAY -> if (!player.autoplay) player.toggle()
            KeyEvent.KEYCODE_MEDIA_PAUSE -> if (player.autoplay) player.toggle()
            KeyEvent.KEYCODE_MEDIA_PLAY_PAUSE -> player.toggle()
            KeyEvent.KEYCODE_MEDIA_NEXT -> if (hasNext) playbackAction(R.string.queue_next)
            KeyEvent.KEYCODE_MEDIA_PREVIOUS -> if (hasPrevious) playbackAction(R.string.queue_previous)
            else -> if (player.seekRangeMs > 0) {
                val direction = if (key == KeyEvent.KEYCODE_MEDIA_REWIND) KeyEvent.KEYCODE_DPAD_LEFT else KeyEvent.KEYCODE_DPAD_RIGHT
                if (dragging) preview?.move(direction, ::transport)
                else player.seekTo(transport(direction, player.positionMs, player.seekRangeMs, false))
            }
        }
        reveal()
        return true
    }

    private fun control(key: Int) {
        val player = surface
        val hidden = videoLayer?.findViewById<View>(R.id.strip)?.visibility == View.INVISIBLE
        if (dragging && key != KeyEvent.KEYCODE_MEDIA_PLAY_PAUSE) {
            when (key) {
                21, 22 -> preview?.move(key, ::transport)
                23, 66 -> preview?.finish(true)
                4, 20 -> preview?.finish(false)
            }
            return
        }
        if (key == 4 && musicView?.reading == true) {
            musicView?.toggleLyrics()
            reveal()
            return
        }
        if (key == KeyEvent.KEYCODE_DPAD_DOWN) {
            reveal()
            if (player != null && playbackState in listOf("ready", "buffering")) showPlaybackChoices()
            return
        }
        if (key == 19 || key in 21..22 && hidden) {
            reveal()
            if (player != null && player.seekRangeMs > 0 && playbackState == "ready") {
                preview?.begin(player.positionMs)
                if (key != 19) preview?.move(key, ::transport)
            }
            return
        }
        if (key in 21..22) {
            reveal()
            if (playerStrip?.move(if (key == 21) -1 else 1) == false && key == 22 && discussion.chatOpen) {
                playerStrip?.yielded = true
                discussion.focusChat()
            }
            return
        }
        if ((key == 23 || key == 66) && !hidden && playbackState != "failed") {
            playerStrip?.choose()
            return
        }
        val overlay = backLayer(!hidden && musicView == null && playbackState != "opening", discussion.chatOpen)
        when (val command = transport(key, player?.positionMs ?: 0, player?.durationMs ?: 0, playbackState == "failed", overlay != null)) {
            -8L -> {
                if (overlay == OverlayLayer.CHAT) {
                    discussion.close()
                    playerStrip?.yielded = false
                }
                dismissedTransport = true
                videoLayer?.let(::renderPlayback)
                return
            }
            -1L -> { closeVideo(); if (combined && channelPage == null) page?.let { renderSearch(it) } }
            -2L -> if (queueRun != null && occurrence == 0L) videoLayer?.let(::finishDirect)
                else if (retryDirect != null) retryDirect?.invoke()
                else if (shuffleOrder != null) shuffleOrder?.let { closeVideo(); openShuffled(it) }
                else if (channelIndex >= 0) playVideo(-1, queued = channelRow[channelIndex], channel = channelRow)
                else if (occurrence != 0L) queueAction("play", occurrence)
                else if (streamRetry != null) playVideo(-1, queued = streamRetry)
                else if (active == 2 && catalog == null) { closeVideo(); libraryRequest("open", playbackIndex) }
                else if (combined) { closeVideo(); activateSearch(playbackIndex) } else playVideo(playbackIndex)
            -3L -> player?.toggle()
            -7L -> playerStrip?.restore()
            -4L, -5L -> getSystemService(AudioManager::class.java).adjustStreamVolume(
                AudioManager.STREAM_MUSIC, if (command == -4L) AudioManager.ADJUST_RAISE else AudioManager.ADJUST_LOWER, AudioManager.FLAG_SHOW_UI)
            else -> if (command >= 0) player?.seekTo(command)
        }
        reveal()
    }

    // screen: docs/screens/now-playing.screen.md#behaviours
    // screen: docs/screens/youtube-playback-controls.screen.md#android-tv
    private fun relatedChoices(): List<PlaybackChoice> {
        if (playbackIndex < 0) return emptyList()
        videoWindow?.let { feed ->
            val entries = feed.entries
            val playing = entries.getOrNull(playbackIndex) ?: return emptyList()
            val separator = getString(R.string.metadata_separator)
            return (1 until entries.size).mapNotNull { step ->
                val index = (playbackIndex + step) % entries.size
                val entry = entries[index]
                val labels = entry.video.recordingLabels()
                if (entry.id == playing.id || !relatedPlayback(true, false, section == sections.lastIndex,
                        playing.video.optString("channel", ""), labels.channel.orEmpty())) return@mapNotNull null
                val byline = labels.byline(separator, entry.video.opt("duration") as? String)
                val detail = listOfNotNull(labels.channel, byline, message(R.string.youtube)).filter { it.isNotBlank() }
                PlaybackChoice(entry.title(dearrow), detail.joinToString(separator), index = index + tabs, historyVideo = entry.id)
            }
        }
        val playing = controls.getOrNull(tabs + playbackIndex) ?: return emptyList()
        val youtube = playing.tag is String
        val search = active == 3 || active == 1 && section == sections.lastIndex
        fun credit(card: Button) = card.getTag(R.id.kicker) as? String
            ?: if (youtube) "" else card.text.toString().substringAfter('\n', "")
        val current = credit(playing)
        val separator = getString(R.string.metadata_separator)
        val sources = mapOf("plex" to message(R.string.plex), "jellyfin" to message(R.string.jellyfin))
        val defaultSource = if (youtube) message(R.string.youtube) else providerTitle()
        val items = mutableListOf<PlaybackChoice>()
        for (step in 1 until controls.size - tabs) {
            val index = tabs + (playbackIndex + step) % (controls.size - tabs)
            val card = controls[index]
            if (card === playing || card.id == R.id.more || (card.tag is String) != youtube) continue
            if (youtube && card.tag == playing.tag) continue
            if (!youtube && (card.getTag(R.id.detail_summary) as? JSONObject)?.optBoolean("playable") != true) continue
            val detail = credit(card)
            if (!relatedPlayback(youtube, active == 2, search, current, detail)) continue
            val title = card.getTag(R.id.detail_title) as? String ?: when {
                youtube && active == 3 -> card.text.toString().substringAfter('\n')
                youtube -> card.text.toString()
                else -> card.text.toString().substringBefore('\n')
            }
            val options = if (youtube || !combined) listOf(null) else rendered.getOrNull(index - tabs) ?: continue
            for (choice in options) {
                val source = choice?.let { sources[it.provider] } ?: defaultSource
                val context = listOfNotNull(detail.ifBlank { null }, card.getTag(R.id.byline) as? String, source)
                    .filter { it.isNotBlank() }.joinToString(separator)
                items.add(PlaybackChoice(title, context, index = index, source = choice, historyVideo = card.tag as? String))
            }
        }
        return items
    }

    private fun queuePicks(rows: org.json.JSONArray?, formatTitles: Boolean): List<QueuePick> {
        if (rows == null) return emptyList()
        return List(rows.length()) { index ->
            val item = rows.getJSONObject(index)
            val source = item.optString("provider")
            QueuePick(item.getLong("entry"), item.recordingTitle(formatTitles && source == "youtube"), source,
                item.getBoolean("failed"), item.getBoolean("selected"))
        }
    }

    private fun showPlaybackChoices() {
        val layer = videoLayer ?: return
        val formatTitles = dearrow
        val profile = owner
        val playing = occurrence
        val removed = playing == 0L && queueRun != null
        val collection = controls
        val video = youtubePlaying
        val session = timeline
        val audio = musicView != null
        val youtube = reportingProvider == "youtube"
        val content = layoutInflater.inflate(R.layout.playback_shelf, findViewById<ViewGroup>(android.R.id.content), false)
        playerStrip?.dismiss()
        optionSheet(AlertDialog.Builder(this).setView(content), contextual = true)
        val sheet = optionsDialog ?: return
        choicesSheet = sheet
        val shelfOpen = java.util.concurrent.atomic.AtomicBoolean(true)
        content.addOnAttachStateChangeListener(object : View.OnAttachStateChangeListener {
            override fun onViewAttachedToWindow(view: View) = Unit
            override fun onViewDetachedFromWindow(view: View) { shelfOpen.set(false) }
        })
        fun valid() = videoLayer === layer && owner == profile && sheet.isShowing && choicesSheet === sheet
        fun siblings(verb: String, index: Int = 0, next: String? = null): JSONObject {
            val payload = JSONObject().put("action", "siblings").put("owner", profile).put("term", "")
                .put("session", session).put("verb", verb).put("index", index).put("next", next)
            return JSONObject(library(filesDir.absolutePath, "", payload.toString()))
        }
        val focusEntry = shelfFocus
        shelfFocus = null
        var queued = emptyList<Long>()
        var switching = false
        var uploads = emptyList<JSONObject>()
        val shelf = PlaybackChoices(content, youtube, scale, ::confirmHistory, { item, image ->
            item.sibling?.let { index ->
                libraryThread.execute {
                    if (!shelfOpen.get()) return@execute
                    val plan = siblings("artwork", index)
                    artwork.execute decode@{
                        val bitmap = loadCardImage(plan) { shelfOpen.get() && !isDestroyed } ?: return@decode
                        val picture = if (audio) framedVideo(bitmap) else homeThumbnail(bitmap)
                        runOnUiThread { if (valid() && image.tag === item) image.setImageBitmap(picture) }
                    }
                }
            }
            if (item.entry != 0L) queueArtwork(item.entry, image)
            item.index?.let { image.setImageBitmap((collection[it].compoundDrawables[1] as? TileArt)?.bitmap) }
            item.thumbnail?.let { url ->
                artwork.execute {
                    if (!shelfOpen.get()) return@execute
                    val bitmap = thumbnail(url)?.takeIf { shelfOpen.get() }?.let { videoBitmap(it, 320) }
                        ?.let(::framedVideo) ?: return@execute
                    runOnUiThread {
                        if (valid() && image.tag === item) image.setImageBitmap(bitmap)
                    }
                }
            }
        }, { item ->
            if (valid() && !switching && !queueBusy) {
                shelfFocus = focusAfterRemoval(queued, item.entry)
                queueAction("remove", item.entry, shelfRemoval = true)
            }
        }) select@{ item ->
            if (!valid() || !starts.resumed || switching) return@select
            if (item.sibling != null) {
                switching = true
                val operation = starts.generation
                val next = java.util.UUID.randomUUID().toString()
                libraryThread.execute {
                    val plan = siblings("play", item.sibling, next)
                    runOnUiThread {
                        switching = false
                        if (videoLayer !== layer || timeline != session || !starts.accepts(operation)) return@runOnUiThread
                        if (plan.optString("kind") == "play") {
                            sheet.dismiss()
                            playVideo(-1, local = plan)
                        } else notifyViewer(R.string.library_error)
                    }
                }
            } else if (item.entry != 0L) {
                sheet.dismiss()
                queueAction("play", item.entry)
            } else if (item.video != null) {
                if (!signedIn || video != youtubePlaying) return@select
                sheet.dismiss()
                val picked = uploads.firstOrNull { it.optString("video") == item.video } ?: return@select
                playVideo(-1, queued = picked, channel = uploads)
            } else if (item.index != null && controls === collection && !libraryBusy) {
                val index = item.index - tabs
                if (videoWindow != null || collection[item.index].tag is String) {
                    sheet.dismiss()
                    playVideo(index)
                    return@select
                }
                val target = collection[item.index]
                if (item.source != null && page == null) return@select
                sheet.dismiss()
                controls[selected].isSelected = false
                selected = item.index
                target.isSelected = true
                when {
                    item.source != null -> openChoice(item.source)
                    active == 2 -> libraryRequest("open", index)
                }
            }
        }
        sheet.setOnKeyListener { _, key, event ->
            if (key == KeyEvent.KEYCODE_DPAD_UP && event.action == KeyEvent.ACTION_DOWN && shelf.atTop()) {
                sheet.dismiss()
                true
            } else false
        }
        sheet.window?.placePlaybackShelf()
        renderPlayback(layer)
        val local = relatedChoices()
        val lookup = !youtube && session != null && local.isEmpty()
        if (video != null && signedIn) {
            val action = Action(35, -1, playbackGeneration, video, owner, background = true)
            channelReply = action to { response ->
                if (valid()) {
                    val rows = response.optJSONArray("videos")
                    uploads = List(rows?.length() ?: 0) { rows!!.getJSONObject(it) }
                        .filter { it.getString("video") != video }.distinctBy { it.getString("video") }
                    val videos = uploads.map { item ->
                            val clock = videoClock(item)
                            PlaybackChoice(item.recordingTitle(formatTitles), listOfNotNull(item.opt("channel") as? String,
                                item.opt("published") as? String, clock)
                                .joinToString(getString(R.string.metadata_separator)), video = item.getString("video"),
                                thumbnail = item.opt("image") as? String)
                        }
                    shelf.related(videos.ifEmpty { relatedChoices() }, rows == null)
                }
            }
            actions.offer(action)
        } else if (!lookup) shelf.related(local, false)
        libraryThread.execute {
            val payload = JSONObject().put("action", "queue").put("owner", profile).put("term", "").put("verb", "list")
            val rows = if (profile == 0L) org.json.JSONArray()
                else JSONObject(library(filesDir.absolutePath, "", payload.toString())).optJSONArray("rows")
            val queue = upcoming(queuePicks(rows, formatTitles), playing, removed)
            runOnUiThread {
                if (videoLayer !== layer || owner != profile || optionsDialog !== sheet || !sheet.isShowing) return@runOnUiThread
                val sources = mapOf("plex" to message(R.string.plex), "jellyfin" to message(R.string.jellyfin),
                    "youtube" to message(R.string.youtube))
                val next = message(R.string.queue_next)
                val separator = getString(R.string.metadata_separator)
                val items = queue.items.mapIndexed { index, item ->
                    val label = if (queue.next == index) next else null
                    PlaybackChoice(item.title, listOfNotNull(label, sources[item.provider]).joinToString(separator), item.entry)
                }
                queued = queue.items.map { it.entry }
                shelf.queue(items, queued.indexOf(focusEntry).takeIf { it >= 0 } ?: queue.next, rows == null)
                if (lookup) {
                    val source = providerTitle()
                    libraryThread.execute {
                        val titles = siblings("list").optJSONArray("titles")
                        val choices = List(titles?.length() ?: 0) {
                            PlaybackChoice(titles!!.getString(it), source, sibling = it)
                        }
                        runOnUiThread { if (valid()) shelf.related(choices, titles == null) }
                    }
                }
            }
        }
    }

    private var channelReply: Pair<Action, (JSONObject) -> Unit>? = null
    private var fixedRate = false
    private var rateChange = 0L
    private var choicesSheet: AlertDialog? = null
    private var shelfFocus: Long? = null
    private var optionsDialog: AlertDialog? = null
    private var subtitleSheet: AlertDialog? = null

    private fun optionSheet(builder: AlertDialog.Builder, contextual: Boolean = false) {
        val sheet = builder.create()
        optionsDialog = sheet
        sheet.setOnDismissListener {
            if (subtitleSheet === sheet) subtitleSheet = null
            if (choicesSheet === sheet) {
                choicesSheet = null
                channelReply = null
            }
            if (optionsDialog === sheet) {
                optionsDialog = null
                reveal()
                playerStrip?.restore()
            }
        }
        sheet.show()
        if (!contextual) sheet.anchorTo(Anchor.TRANSPORT, scale)
    }

    // screen: docs/screens/youtube-playback-controls.screen.md#android-tv
    private fun playbackIcons(player: VideoSurface?): List<Int> = buildList {
        if (playbackState == "opening") return@buildList
        if (playbackState == "failed") { add(R.string.retry); return@buildList }
        if (player == null) return@buildList
        if (hasPrevious) add(R.string.queue_previous)
        add(if (player.autoplay) R.string.pause else R.string.play)
        if (hasNext) add(R.string.queue_next)
        if (player.behind) add(R.string.jump_live)
        if (musicView != null) add(if (musicView?.reading == true) R.string.credits else R.string.lyrics)
        if (occurrence == 0L && combined && (rendered.getOrNull(playbackIndex)?.size ?: 0) > 1) add(R.string.find_source)
        if (reportingProvider == "twitch") add(R.string.chat)
        if (youtubePlaying != null && signedIn) {
            add(if (rating == 2) R.string.yt_unlike else R.string.yt_like)
            add(if (rating == 4) R.string.yt_undislike else R.string.yt_dislike)
            add(R.string.comments)
            if (player.live) add(R.string.chat)
            add(R.string.yt_channel)
            add(R.string.yt_later)
            add(R.string.yt_playlists)
        }
        if (occurrence == 0L && playbackIndex >= 0) add(R.string.queue_add)
        add(R.string.queue)
        if (!fixedRate && !player.live) add(R.string.speed)
        if ((renditions?.names?.size ?: 0) > 1 || player.choices(C.TRACK_TYPE_AUDIO).size > 1) add(R.string.track_audio)
        if (recordingCaptions != null || player.choices(C.TRACK_TYPE_TEXT).isNotEmpty()) add(R.string.track_text)
        if (recordingCaptions?.enabled == true || player.hasSelected(C.TRACK_TYPE_TEXT)) add(R.string.subtitle_adjust)
        if (delivery?.ready == true || (renditions?.heights?.size ?: 0) > 1 || player.choices(C.TRACK_TYPE_VIDEO).size > 1) add(R.string.quality)
    }

    private fun playbackAction(title: Int) {
        if (dragging) preview?.finish(false)
        reveal()
        if (title == R.string.retry) { control(KeyEvent.KEYCODE_ENTER); return }
        val player = surface ?: return
        when (title) {
            R.string.playback_more -> {
                val choices = transportActions(playbackIcons(player)).more
                if (choices.isEmpty()) return
                val names = choices.map { message(it) }.toTypedArray()
                optionSheet(AlertDialog.Builder(this).setTitle(title).choices(names) { menu, index ->
                    menu.dismiss()
                    val action = choices[index]
                    if (surface === player && action in playbackIcons(player)) playbackAction(action)
                })
                return
            }
            R.string.play, R.string.pause -> { control(KeyEvent.KEYCODE_MEDIA_PLAY_PAUSE); return }
            R.string.lyrics, R.string.credits -> {
                musicView?.toggleLyrics()
                updateLyrics()
                reveal()
                return
            }
            R.string.jump_live -> { player.jumpLive(); return }
            R.string.comments, R.string.chat -> {
                if (reportingProvider == "twitch") {
                    val stream = streamRetry ?: return
                    playerStrip?.yielded = true
                    discussion.openTwitch(stream.getString("channel"), stream.getString("broadcasterId"),
                        videoLayer, glass, scale, motion) {
                        if (surface === player) {
                            reveal()
                            playerStrip?.restore()
                        }
                    }
                    playerStrip?.dismiss()
                    videoLayer?.let(::renderPlayback)
                } else youtubePlaying?.let {
                    playerStrip?.yielded = title == R.string.chat
                    discussion.open(it, videoLayer, title == R.string.chat, glass, scale, motion) {
                        if (surface === player) {
                            reveal()
                            playerStrip?.restore()
                        }
                    }
                    playerStrip?.dismiss()
                    videoLayer?.let(::renderPlayback)
                }
                return
            }
            R.string.yt_like, R.string.yt_unlike, R.string.yt_dislike, R.string.yt_undislike -> {
                accountAction(when {
                    rating == 0 -> 1
                    title == R.string.yt_unlike || title == R.string.yt_undislike -> 3
                    title == R.string.yt_like -> 2
                    else -> 4
                }, -1)
                return
            }
            R.string.yt_channel -> { accountAction(29, -1); return }
            R.string.yt_later -> { accountAction(8, -1); return }
            R.string.yt_playlists -> { accountAction(32, -1); return }
            R.string.queue_add -> { addToQueue(playbackIndex); return }
            R.string.queue -> { showQueue(); return }
            R.string.subtitle_adjust -> { adjustSubtitles(player); return }
            R.string.queue_next -> { stepVideo(true); return }
            R.string.queue_previous -> { stepVideo(false); return }
        }
        val rates = generateSequence(0) { it + 1 }.map { rate(player.live, it) }.takeWhile { it > 0 }.toList()
        val picker = AlertDialog.Builder(this).setTitle(title)
        val locale = resources.configuration.locales[0]
        val captions = recordingCaptions
        val recording = renditions
        val libraryVideo = delivery
        if (title == R.string.track_audio && recording != null && recording.names.size > 1) {
            optionSheet(picker.checkedChoices(recording.names.toTypedArray(), recording.audioIndex) { menu, index ->
                menu.dismiss()
                if (recording === renditions) recording.chooseAudio(index)
            })
        } else if (title == R.string.quality && libraryVideo != null) {
            val versions = libraryVideo.versions
            val files = if (versions.canChoose(libraryVideo.mode)) versions.labels.mapIndexed { index, raw ->
                val label = raw.replace(" · ", getString(R.string.metadata_separator))
                if (index == versions.selected && libraryVideo.mode == VideoDelivery.AUDIO)
                    getString(R.string.setting_summary, label, "AAC") else label
            } else emptyList()
            val modes = libraryVideo.modes.filter { versions.selected == 0 && (files.isEmpty() || it != VideoDelivery.ORIGINAL) }
            val labels = files + modes.map { getString(libraryVideo.label(it)) }
            val checked = if (files.isEmpty()) modes.indexOf(libraryVideo.mode) else versions.selected
            optionSheet(picker.checkedChoices(labels.toTypedArray(), checked) { menu, index ->
                menu.dismiss()
                if (libraryVideo === delivery) {
                    if (index < files.size) libraryVideo.selectFile(index)
                    else libraryVideo.select(modes[index - files.size])
                }
            })
        } else if (title == R.string.quality && recording != null) {
            val labels = recording.heights.map { getString(R.string.resolution, it) }
            optionSheet(picker.checkedChoices(labels.toTypedArray(), recording.index) { dialog, index ->
                dialog.dismiss()
                if (recording === renditions) recording.chooseHeight(recording.heights[index])
            })
        } else if (title == R.string.quality) {
            val tracks = videoChoices(player)
            val labels = listOf(message(R.string.track_auto)) + tracks.map { getString(R.string.resolution, it.format.height) }
            val selected = tracks.indexOfFirst { it.override == player.manualVideo } + 1
            optionSheet(picker.checkedChoices(labels.toTypedArray(), selected) { dialog, index ->
                if (surface === player) {
                    val choice = tracks.getOrNull(index - 1)
                    if (player.choose(C.TRACK_TYPE_VIDEO, choice)) playbackPreferences?.height = choice?.format?.height
                    else notifyViewer(R.string.track_failed)
                }
                dialog.dismiss()
            })
        } else if (title == R.string.track_text && captions != null && libraryVideo?.mode != VideoDelivery.ORIGINAL) {
            optionSheet(picker.checkedChoices(captions.labels.toTypedArray(), captions.selected) { d, index ->
                if (surface === player && recordingCaptions === captions) {
                    captions.choose(index) { playbackPreferences?.saveText(it) }
                }
                d.dismiss()
            })
        } else if (title == R.string.find_source) {
            val choices = rendered[playbackIndex]
            optionSheet(picker.checkedChoices(choices.map { sourceName(it) }.toTypedArray(),
                choices.indexOfFirst { it.provider == provider }) { d, index ->
                d.dismiss()
                if (surface === player && choices[index].provider != provider) {
                    val position = player.positionMs
                    val autoplay = player.autoplay
                    val speed = player.ratePercent
                    val prior = SourceTracks(player, delivery?.currentFile())
                    val shuffle = shuffleOrder
                    beginChange()
                    closeVideo()
                    openChoice(choices[index], position, autoplay, speed, prior, shuffle)
                }
            })
        } else if (title == R.string.speed) {
            val format = android.icu.text.NumberFormat.getNumberInstance(locale)
            val labels = rates.map { getString(R.string.rate_label, format.format(it / 100.0)) }.toTypedArray()
            optionSheet(picker.checkedChoices(labels, rates.indexOf(player.ratePercent)) { d, index ->
                if (surface === player && !player.live) {
                    val change = ++rateChange
                    player.speed(rates[index] / 100f)
                    videoLayer?.postDelayed({
                        if (change != rateChange || surface !== player) return@postDelayed
                        if (player.ratePercent == rates[index]) playbackPreferences?.speed = rates[index]
                        else if (playbackState == "ready") {
                            fixedRate = player.ratePercent == 100
                            videoLayer?.let(::renderPlayback)
                            android.widget.Toast.makeText(this, R.string.rate_failed, android.widget.Toast.LENGTH_LONG).show()
                        }
                    }, 1000)
                }
                d.dismiss()
            })
        } else {
            val text = title == R.string.track_text
            val type = if (text) C.TRACK_TYPE_TEXT else C.TRACK_TYPE_AUDIO
            val tracks = player.choices(type)
            val descriptions = tracks.map { track ->
                val format = track.format
                val language = format.language?.takeUnless { it == "und" }?.let {
                    java.util.Locale.forLanguageTag(it).getDisplayName(locale)
                }
                val channels = when (format.channelCount) {
                    1 -> R.string.mono
                    2 -> R.string.stereo
                    6 -> R.string.surround_51
                    8 -> R.string.surround_71
                    else -> null
                }
                val codec = if (text) null else audioName(format.codecs, format.sampleMimeType)
                trackDescription(language, format.label, codec, channels?.let(::message), getString(R.string.metadata_separator))
            }
            val counts = descriptions.groupingBy { it }.eachCount()
            val names = descriptions.mapIndexed { i, label ->
                if (label.isNotEmpty() && counts[label] == 1) label else {
                    val number = getString(R.string.track_number, i + 1)
                    listOf(label, number).filter(String::isNotEmpty).joinToString(getString(R.string.metadata_separator))
                }
            }
            val offset = if (text) 1 else 0
            val files = if (text) captions?.labels?.drop(1).orEmpty().map {
                if (it.endsWith(" - External", ignoreCase = true)) it else getString(R.string.track_file, it)
            } else emptyList()
            val labels = if (text) listOf(message(R.string.track_off)) + names + files else names
            val selected = if (text && captions != null && captions.selected > 0) tracks.size + captions.selected
                else tracks.indexOfFirst { it.selected } + offset
            optionSheet(picker.checkedChoices(labels.toTypedArray(), selected) { d, index ->
                val choice = tracks.getOrNull(index - offset)
                val accepted = when {
                    surface !== player || (text && recordingCaptions !== captions) -> false
                    text && index > tracks.size && captions != null -> {
                        captions.choose(index - tracks.size) { playbackPreferences?.saveText(it) }
                        true
                    }
                    text && libraryVideo != null -> libraryVideo.chooseNative(choice)
                    else -> player.choose(type, choice)
                }
                if (!accepted) {
                    android.widget.Toast.makeText(this, R.string.track_failed, android.widget.Toast.LENGTH_SHORT).show()
                } else if (text && index <= tracks.size) playbackPreferences?.saveText(choice?.identity())
                else if (!text && choice != null) playbackPreferences?.saveAudio(choice.identity())
                d.dismiss()
            })
        }
    }

    // screen: docs/screens/tv-subtitle-controls.screen.md
    private var subtitleLook = SubtitleLook()
    private var subtitleOffset = 0

    private fun adjustSubtitles(player: VideoSurface) {
        val layer = videoLayer ?: return
        val view = layer.findViewById<androidx.media3.ui.SubtitleView>(R.id.captions)
        val margin = (view.layoutParams as android.widget.FrameLayout.LayoutParams).topMargin
        val timed = recordingCaptions?.takeIf { it.enabled }
        val profile = owner
        val panel = SubtitlePanel(this, subtitleLook, timed?.let { subtitleOffset }, scale, { look ->
            if (videoLayer !== layer) return@SubtitlePanel
            subtitleLook = look
            view.wear(look, layer.height, margin)
        }, { offset ->
            if (surface !== player) return@SubtitlePanel
            subtitleOffset = offset
            recordingCaptions?.offsetMs = offset
        }) { look ->
            val prefs = preferences ?: return@SubtitlePanel
            if (owner != profile) return@SubtitlePanel
            val next = JSONObject(prefs.toString())
            for ((key, value) in look.stored()) next.put(key, value)
            storePreferences(next) { saved -> if (!saved && videoLayer === layer) notifyViewer(R.string.storage_error) }
        }
        optionSheet(panel.builder(), contextual = true)
        subtitleSheet = optionsDialog
        renderPlayback(layer)
        optionsDialog?.let(panel::attach)
    }

    // screen: docs/screens/livestreams.screen.md#behaviours
    private val liveBadge by lazy { LiveBadge(this) }

    private fun videoClock(video: JSONObject) = if (video.optBoolean("live"))
        liveBadge.label(video.opt("views") as? String) else video.opt("duration") as? String

    // screen: docs/screens/youtube-playback-controls.screen.md#android-tv
    private fun playbackMetadata(video: JSONObject) = if (video.optBoolean("live"))
        youtubeAudience(video)
    else video.recordingLabels().playback(getString(R.string.metadata_separator))

    private val sponsorSeek = SponsorSeek()
    private var dismissedTransport = false

    private fun reveal() {
        sponsorSeek.cancel()
        dismissedTransport = false
        revealUntil = SystemClock.uptimeMillis() + 3000
        videoLayer?.let { renderPlayback(it) }
    }

    // screen: docs/screens/now-playing.screen.md
    private fun updateLyrics() {
        val session = timeline ?: return
        val player = surface ?: return
        val source = reportingProvider
        val profile = owner
        musicView?.updateLyrics(libraryThread, player.positionMs, player.durationMs) { action, position, duration ->
            val payload = JSONObject().put("action", action).put("owner", profile).put("term", "")
                .put("provider", source).put("session", session)
                .put("position", position).put("duration", duration).toString()
            JSONObject(library(filesDir.absolutePath, "", payload))
        }
    }

    private var nextReportCheck = 0L
    private val tick = object : Runnable {
        override fun run() {
            val layer = videoLayer ?: return
            val now = SystemClock.uptimeMillis()
            if (now >= nextReportCheck) {
                if (dragging && preview?.following == true && surface?.playing == true && now > revealUntil) {
                    preview?.finish(false, silent = true)
                }
                if (reportingProvider == "youtube" && !dragging && playbackState == "ready") {
                    surface?.let { community.skip(it, sponsorSeek::begin) }
                }
                reportClock(false)
                if (watchedEntry != 0L && !queueBusy) {
                    surface?.let { player ->
                        if (player.playing && !player.live && watchedEnough(player.positionMs, player.durationMs)) {
                            queueAction("remove", watchedEntry, watched = true)
                        }
                    }
                }
                val visible = layer.findViewById<View>(R.id.strip).visibility == View.VISIBLE
                if (playbackRefreshNeeded(visible, shouldHidePlayback(), showingLiveJump, surface?.behind == true)) {
                    renderPlayback(layer)
                }
                nextReportCheck = now + 300
            }
            if (musicView?.reading == true) updateLyrics()
            val captions = recordingCaptions
            if (captions?.enabled == true) captions.update(surface?.positionMs ?: 0)
            layer.postDelayed(this, when {
                captions?.enabled == true -> 40L
                musicView?.reading == true -> 120L
                else -> 350L
            })
        }
    }

    // spec: docs/specs/tv-library.spec.md#timeline
    private var timeline: String? = null
    private var youtubePlaying: String? = null
    private var lastTransport = ""
    private var nextReport = 0L

    private fun historyItem(video: String, session: String): org.json.JSONArray {
        val seed = session.replace("-", "").take(24).chunked(2).map { it.toInt(16) }
        return org.json.JSONArray().put(video).put(org.json.JSONArray(seed))
    }

    private fun reportClock(stopped: Boolean) {
        val session = timeline ?: return
        val player = surface ?: return
        if (player.live || player.durationMs <= 0 || (lastTransport.isEmpty() && !player.playing)) return
        if (!stopped && playbackState != "ready") return
        val state = if (stopped) "stopped" else if (player.playing) "playing" else "paused"
        val now = SystemClock.uptimeMillis()
        if (state == lastTransport && (state == "paused" || now < nextReport)) return
        nextReport = now + 10000
        lastTransport = state
        youtubePlaying?.let { video ->
            if (!signedIn) return
            if (stopped && player.positionMs > 0) {
                val percent = (player.positionMs.toDouble() / player.durationMs * 100).toInt().coerceIn(1, 100)
                videoWindow?.entries?.getOrNull(playbackIndex)?.takeIf { it.id == video }?.video?.put("watchedPercent", percent)
                val card = controlAt(playbackIndex + tabs)
                if (card != null && card.tag == video) {
                    val previous = card.getTag(R.id.duration_label) as? VideoOverlay
                    if (previous != null && !previous.live) {
                        card.setTag(R.id.duration_label, previous.copy(watched = percent))
                        (card.compoundDrawables[1] as? TileArt)?.watched(percent)
                    }
                }
            }
            val progress = historyItem(video, session)
                .put(player.positionMs).put(player.durationMs).put(stopped)
            actions.offer(Action(6, 0, playbackGeneration, progress.toString(), owner))
            return
        }
        val payload = JSONObject().put("action", "timeline").put("owner", owner).put("term", "")
            .put("provider", reportingProvider).put("session", session).put("state", state)
            .put("position", player.positionMs).put("duration", player.durationMs).toString()
        libraryThread.execute {
            val result = JSONObject(library(filesDir.absolutePath, "", payload))
            if (result.optString("kind") != "saved") runOnUiThread {
                if (timeline == session) status.text = message(R.string.progress_failed)
            }
        }
    }

    private fun shouldHidePlayback() = transportHidden(
        modal = discussion.visible || choicesSheet?.isShowing == true || subtitleSheet?.isShowing == true,
        held = musicView != null || optionsDialog?.isShowing == true || dragging,
        dismissed = dismissedTransport,
        playing = sponsorSeek.active || surface?.playing == true,
        expired = SystemClock.uptimeMillis() > revealUntil
    )

    private fun positionCaptions(layer: View, strip: View) {
        val sheet = choicesSheet?.takeIf { it.isShowing }?.window?.attributes
        positionPlayerCaptions(layer, strip, sheet?.let { it.height + it.y })
    }

    private fun renderPlayback(layer: View) {
        val player = surface
        val strip = layer.findViewById<View>(R.id.strip)
        val hide = shouldHidePlayback()
        layer.findViewById<PlaybackWait>(R.id.playback_wait).pending(
            !hide && motion && (stepping || playbackState == "opening" || playbackState == "buffering")
        )
        if (hide) playbackClock?.stop() else playbackClock?.refresh(dragging)
        showingLiveJump = player?.behind == true
        strip.visibility = if (hide) View.INVISIBLE else View.VISIBLE
        layer.findViewById<View>(R.id.videoHeading).visibility =
            if (hide || musicView != null) View.INVISIBLE else View.VISIBLE
        positionCaptions(layer, strip)
        if (hide) {
            if (!discussion.visible && choicesSheet?.isShowing != true && subtitleSheet?.isShowing != true) playerStrip?.hide()
            return
        }
        playerStrip?.feedback(if (stepping) R.string.preparing else when (playbackState) {
            "opening" -> R.string.preparing
            "failed" -> R.string.play_failed
            "buffering" -> R.string.buffering
            else -> null
        })
        playerStrip?.show(transportActions(playbackIcons(player)).direct)
        if (playbackState == "ready" && !ratingRequested && signedIn && youtubePlaying != null) {
            ratingRequested = true
            actions.offer(Action(1, -1, playbackGeneration, youtubePlaying!!, owner, background = true))
        }
    }

    // spec: docs/specs/tv-library.spec.md#sessions
    // screen: docs/screens/tv-search.screen.md
    private var page: SearchPage? = null
    private var rendered: List<List<SearchChoice>> = emptyList()
    private var choosingForSearch = false
    private val starts = PlaybackStarts()

    // screen: docs/screens/tv-home.screen.md#for-you
    private var visibleCategories = emptyList<HomeCategory>()

    // The list is a shortcut into the one Home. A shelf is found again by identity when chosen,
    // because a late provider can move it while the list is open.
    private fun homeMenu() {
        val rows = shelves.headings().map { it.first }
        val pinned = visibleCategories.filter { it.library }
        if (rows.isEmpty() && pinned.isEmpty()) return
        val labels = rows.map { it.title.ifEmpty { message(R.string.for_you) } } + pinned.map { it.title }
        dialog = AlertDialog.Builder(this).setTitle(R.string.yt_home)
            .choices(labels.toTypedArray()) { _, index ->
                val shelf = rows.getOrNull(index)
                if (shelf == null) {
                    val key = pinned[index - rows.size].key
                    openLibrary(key.startsWith("plex:"), key)
                } else if (catalog == null && active == 0) {
                    shelves.headings().firstOrNull { it.first == shelf }?.let { send(-4, tabs + it.second) }
                }
            }
            .show().anchorTo(Anchor.COLLECTION, scale).also {
                it.listView.restoreRow(if (selected >= tabs) shelves.ordinal(selected - tabs) else 0)
            }
    }

    /** What Home reads: whether the libraries and the account take part. */
    private data class HomePlan(val local: Boolean, val account: Boolean)

    // One derivation for the open and for its prefetch, so both ask for the same content.
    private fun homePlan(): HomePlan {
        val keys = visibleCategories.map { it.key }
        return HomePlan("resume" in keys || "recent" in keys, "youtube" in keys)
    }

    private fun enterHome() {
        if (owner == 0L) { profilePicker(forHome = true); return }
        controlAt(selected)?.isSelected = false
        resetGrid()
        active = 0
        selected = activeTab
        libraryBusy = false
        controls[activeTab].isSelected = true
        controls[activeTab].requestFocus()
        rendered = emptyList()
        term = ""
        val keys = visibleCategories.filterNot { it.library }.map { it.key }
        val (local, account) = homePlan()
        val home = SearchPage(++request, term, local, account, keys.toSet())
        page = home
        status.text = message(R.string.home_pending)
        status.alpha = 0f
        findViewById<GridLayout>(R.id.grid).columnCount = columns
        loading(LoadingScene.Layout.HOME)
        if (account) {
            startAccount()
            section = 0
            submit(0, section)
        }
        if (local) pollResults(home, "home", "mixed")
        loadHomeLive(home, account)
    }

    private fun featuredCard(): Button? = if (selected >= tabs) controlAt(selected)
        else controls.getOrNull(tabs + shelves.lead)

    // screen: docs/screens/tv-home.screen.md#queue

    private fun feature() {
        val card = featuredCard()
        val deep = !featureActions.hasFocus() && if (shelves.enabled) !shelves.first(selected - tabs)
            else selected - tabs >= findViewById<GridLayout>(R.id.grid).columnCount
        val region = findViewById<View>(R.id.feature)
        val count = findViewById<GridLayout>(R.id.grid).columnCount
        val height = resources.getDimensionPixelSize(featureHeight(count))
        if (region.layoutParams.height != height) region.layoutParams = region.layoutParams.apply { this.height = height }
        if (deep && card != null && !shelves.enabled) rail.describe(card)
        if (deep || card == null || card.tag is HomeAction) {
            if (region.visibility == View.VISIBLE) {
                region.visibility = View.GONE
                resetLogo()
                findViewById<HomeBackdrop>(R.id.backdrop).show(null, false, false)
                findViewById<NavigationBar>(R.id.navigation).sample(null)
                findViewById<android.widget.ImageView>(R.id.feature_art).setImageDrawable(null)
            }
            return
        }
        val video = card.tag is String
        val fields = card.getTag(R.id.detail_summary) as? JSONObject
        val live = card.tag as? HomeLiveCard
        val playable = video || live != null || fields?.optBoolean("playable") == true
        val sources = rendered.getOrNull(if (selected < tabs) shelves.lead else selected - tabs).orEmpty()
        val multiple = catalog == null && (sources.size > 1 || live?.alternatives?.isNotEmpty() == true)
        val resume = fields?.optLong("resume") ?: 0L
        val primary = when {
            multiple -> message(R.string.find_source)
            !playable -> message(R.string.open_item)
            video && (card.getTag(R.id.duration_label) as? VideoOverlay)?.watched in 1..99 -> message(R.string.resume)
            !video && resume > 0 -> getString(R.string.continue_item, android.text.format.DateUtils.formatElapsedTime(resume))
            else -> message(R.string.play)
        }
        findViewById<Button>(R.id.feature_start).apply {
            if (text != primary) {
                text = primary
                setCompoundDrawablesRelativeWithIntrinsicBounds(if (playable && !multiple) R.drawable.player_play else 0, 0, 0, 0)
            }
        }
        findViewById<Button>(R.id.feature_more).apply {
            visibility = if (live?.station == true) View.GONE else View.VISIBLE
            setText(when { live != null -> R.string.streams_remove; video -> R.string.queue_add; else -> R.string.full_details })
        }
        findViewById<TextView>(R.id.headline).setTextSize(android.util.TypedValue.COMPLEX_UNIT_PX,
            resources.getDimension(if (video) R.dimen.video_title else R.dimen.cinema_title) * scale.coerceAtMost(1.03f))
        val lines = if (count == 3) 1 else 2
        findViewById<TextView>(R.id.headline).apply { if (maxLines != lines) maxLines = lines }
        val art = findViewById<android.widget.ImageView>(R.id.feature_art)
        (art.parent as View).visibility = if (catalog != null && sidebar.visible) View.GONE else View.VISIBLE
        val preview = resources.getDimensionPixelSize(videoHeight(count))
        if (art.layoutParams.height != preview) art.layoutParams = art.layoutParams.apply { this.height = preview }
        titleArtwork(sources)
        val tile = card.compoundDrawables[1] as? TileArt
        val bitmap = heroImage ?: tile?.bitmap
        val wide = !video && sources.isNotEmpty()
        val backdrop = findViewById<HomeBackdrop>(R.id.backdrop)
        when {
            !wide -> backdrop.show(bitmap, false, motion)
            heroResolved && bitmap != null -> backdrop.resolve(bitmap, motion)
            else -> backdrop.placeholder(tile?.underlay)
        }
        findViewById<NavigationBar>(R.id.navigation).sample(if (wide && glass) tile?.diffusion else null)
        art.clipToOutline = true
        art.visibility = if (bitmap != null && !wide) View.VISIBLE else View.INVISIBLE
        if (art.visibility == View.VISIBLE && bitmap != null) {
            val ratio = bitmap.width.toFloat() / bitmap.height
            val target = (preview * minOf(16f / 9, ratio)).toInt().coerceAtLeast(1)
            if (art.layoutParams.width != target) art.layoutParams = art.layoutParams.apply { width = target }
            art.setImageBitmap(bitmap)
        } else {
            art.setImageDrawable(null)
            val target = preview * 16 / 9
            if (art.layoutParams.width != target) art.layoutParams = art.layoutParams.apply { width = target }
        }
        val detail = card.getTag(R.id.kicker) as? String
        findViewById<TextView>(R.id.kicker).apply {
            text = detail?.replace(" · ", getString(R.string.metadata_separator))
            visibility = if (text.isNullOrBlank()) View.GONE else View.VISIBLE
        }
        findViewById<TextView>(R.id.byline).apply {
            val provenance = when {
                (card.getTag(R.id.duration_label) as? VideoOverlay)?.live == true -> message(R.string.live)
                else -> null
            }
            text = listOfNotNull(provenance, card.getTag(R.id.byline) as? String)
                .filter(String::isNotBlank).distinct().joinToString(getString(R.string.metadata_separator))
            visibility = if (text.isNullOrEmpty()) View.GONE else View.VISIBLE
        }
        findViewById<TextView>(R.id.headline).text = if (video) card.text else card.text.toString().substringBefore('\n')
        findViewById<View>(R.id.feature).visibility = View.VISIBLE
    }

    private var heroResolved = false
    private var heroImage: android.graphics.Bitmap? = null
    private var logoSources = emptyList<SearchChoice>()
    @Volatile private var logoRevision = 0L

    private fun resetLogo() {
        logoSources = emptyList()
        heroResolved = false
        heroImage = null
        logoRevision++
        findViewById<TitleHeadline>(R.id.headline).logo = null
    }

    // Only fetch the settled title. A late server merge can add an alternative logo.
    // screen: docs/screens/tv-home.screen.md#featured-artwork
    private fun titleArtwork(sources: List<SearchChoice>) {
        if (logoSources == sources) return
        resetLogo()
        if (sources.isEmpty()) return
        logoSources = sources
        val revision = logoRevision
        val ticket = request
        val viewer = owner
        val query = page?.ticket ?: return
        val title = findViewById<TitleHeadline>(R.id.headline)
        val displayWidth = resources.displayMetrics.widthPixels
        fun current() = revision == logoRevision && ticket == request
        title.postDelayed({
            if (!current() || isDestroyed || active != 0) return@postDelayed
            libraryThread.execute {
                val plans = sources.map { source ->
                    if (!current()) return@execute
                    val payload = JSONObject().put("action", "artwork").put("owner", viewer).put("term", "")
                        .put("provider", source.provider).put("index", source.index).put("query", query)
                    JSONObject(library(filesDir.absolutePath, "", payload.toString()))
                }
                runOnUiThread enqueue@{
                    if (!current() || isDestroyed || active != 0) return@enqueue
                    artwork.execute full@{
                        val still = homeStill(plans, displayWidth, ::current)
                        if (!current()) return@full
                        runOnUiThread {
                            if (current() && !isDestroyed && active == 0) {
                                heroResolved = true
                                heroImage = still
                                val tile = featuredCard()?.compoundDrawables?.get(1) as? TileArt
                                (still ?: tile?.bitmap)?.let { findViewById<HomeBackdrop>(R.id.backdrop).resolve(it, motion) }
                            }
                        }
                    }
                    artwork.execute decode@{
                        for (plan in plans) {
                            if (!current()) return@decode
                            val logo = loadTitleLogo(plan) ?: continue
                            runOnUiThread publish@{
                                if (!current() || active != 0 || isDestroyed) return@publish
                                title.logo = logo
                            }
                            return@decode
                        }
                    }
                }
            }
        }, 240)
    }

    // screen: docs/screens/tv-search.screen.md#behaviours
    private val finder by lazy { SearchPanel(this, ::finderArt, ::findMedia, ::openHit, ::leaveFinder, ::reloadCollection, ::pickFilter) { pageHits() } }
    private var recentTerms = emptyList<String>()
    private var enterOnArrival = false

    private fun enterSearch() {
        if (owner == 0L) { profilePicker(forSearch = true); return }
        val ticket = ++request
        controlAt(selected)?.isSelected = false
        resetGrid()
        page = null
        rendered = emptyList()
        active = 3
        selected = activeTab
        libraryBusy = false
        controls[selected].isSelected = true
        status.text = ""
        recentTerms = emptyList()
        // The page behind keeps its state for playback but gives up focus and the stage.
        findViewById<ViewGroup>(R.id.home_content).descendantFocusability = ViewGroup.FOCUS_BLOCK_DESCENDANTS
        findViewById<View>(R.id.browse_content).alpha = 0f
        filterPicks = emptyMap()
        foundHits = emptyList()
        finder.show(findViewById(R.id.home_root), scale, glass, motion)
        finder.filters(filterMenus(emptyList()))
        searchRequest("recent", ticket) { response ->
            val terms = response.optJSONArray("terms")
            if (terms == null) { notifyViewer(R.string.storage_error); return@searchRequest }
            recentTerms = List(terms.length()) { terms.getString(it) }
            finder.recents(recentTerms)
        }
    }

    private fun closeFinder() {
        if (!finder.visible) return
        finder.hide()
        findViewById<ViewGroup>(R.id.home_content).descendantFocusability = ViewGroup.FOCUS_BEFORE_DESCENDANTS
        findViewById<View>(R.id.browse_content).alpha = 1f
    }

    private fun leaveFinder(): Boolean {
        openingChannel = null
        request++
        busy = false
        cancelBrowsing()
        returnHome()
        return true
    }

    private fun searchRequest(action: String, ticket: Long, data: JSONObject = JSONObject(), done: (JSONObject) -> Unit) {
        val payload = data.put("action", action).put("owner", owner).put("term", page?.text ?: "")
            .put("query", page?.ticket ?: ticket).toString()
        libraryThread.execute {
            // Navigation can discard a read, but a confirmed edit precedes the next queued read.
            if (request != ticket && action != "setWatched") return@execute
            val result = JSONObject(library(filesDir.absolutePath, "", payload))
            runOnUiThread {
                if (combined && ticket == request && !isDestroyed) done(result)
            }
        }
    }

    private fun findMedia(query: String) {
        controlAt(selected)?.isSelected = false
        selected = activeTab
        controls[activeTab].isSelected = true
        pictured.forEach { (it.getTag(R.id.feature_art) as? ArtworkRequest)?.cancelled = true }
        pictured.clear()
        boundPage = null
        boundVideos = null
        findViewById<GridLayout>(R.id.grid).removeAllViews()
        controls = controls.take(tabs)
        rendered = emptyList()
        busy = false
        cancelBrowsing()
        val search = SearchPage(++request, query)
        page = search
        term = query
        // Tags and channels come from the results, so a new term starts them clear.
        filterPicks = filterPicks - "tags" - "channels"
        foundHits = emptyList()
        finder.filters(filterMenus(foundHits))
        findViewById<GridLayout>(R.id.grid).columnCount = columns
        recentTerms = rememberTerm(recentTerms, query)
        finder.term(query)
        finder.recents(recentTerms)
        enterOnArrival = true
        startAccount()
        submit(0, sections.lastIndex)
        pollResults(search, "find")
        search.broadcastsExpected = 2
        searchBroadcasts(owner, query, liveTv, twitchAccount) { source, cards, failed ->
            if (page !== search || search.ticket != request) return@searchBroadcasts
            search.broadcasts[source] = cards
            if (failed) search.broadcastFailures.add(source)
            showHits(search)
        }
        showHits(search)
    }

    // screen: docs/screens/tv-search.screen.md#data
    private fun showHits(search: SearchPage) {
        if (!finder.visible || page !== search || search.ticket != request) return
        val gap = getString(R.string.metadata_separator)
        val today = java.time.LocalDate.now()
        val videos = search.videos?.optJSONArray("videos")
        val hits = buildList {
            for (index in 0 until (videos?.length() ?: 0)) {
                val video = requireNotNull(videos).getJSONObject(index)
                val live = video.optBoolean("live")
                val labels = video.recordingLabels()
                val id = video.getString("id")
                val title = video.recordingTitle(dearrow)
                add(SearchHit(if (live) Origin.LIVE else Origin.VIDEOS, Frame.WIDE, "${search.ticket}:video:$id",
                    title, if (live) labels.channel.orEmpty() else labels.credit("\n"), index, video, videoClock(video),
                    HitFacts(if (live) null else clockSeconds(video.opt("duration") as? String), if (live) 0 else ageDays(labels.age),
                        labels.channel, emptyList(), video.optBoolean("music"), namesPodcast(title.toString(), labels.channel), search.sponsored[id])))
            }
            search.rows.forEachIndexed { index, row ->
                val choice = search.choices(index).firstOrNull() ?: return@forEachIndexed
                val frame = when (row.optString("media")) {
                    "title" -> Frame.POSTER
                    "music", "track" -> Frame.SQUARE
                    else -> Frame.WIDE
                }
                add(SearchHit(Origin.LIBRARY, frame, "${search.ticket}:${choice.provider}:${choice.index}", row.getString("title"),
                    row.getString("detail").replace(" · ", gap), index, choice, null,
                    HitFacts(ageDays = yearAgeDays(row.getString("detail"), today), music = frame == Frame.SQUARE,
                        podcast = namesPodcast(row.getString("title")))))
            }
            search.channels.take(6).forEachIndexed { index, channel ->
                add(SearchHit(Origin.VIDEOS, Frame.ROUND, "${search.ticket}:channel:" + channel.getString("id"),
                    channel.getString("title"), message(R.string.yt_channel), index, channel, null,
                    HitFacts(channel = channel.getString("title"))))
            }
            search.broadcasts["twitch"].orEmpty().take(12).forEachIndexed { index, live ->
                val record = live.record
                add(SearchHit(Origin.LIVE, Frame.WIDE, "${search.ticket}:" + live.key, record.getString("title"),
                    listOfNotNull(record.opt("author") as? String, record.opt("game") as? String).joinToString("\n"), index, live,
                    liveBadge.label(null, record.optLong("viewers", -1)),
                    HitFacts(ageDays = 0, channel = record.opt("author") as? String, tags = listOfNotNull(record.opt("game") as? String),
                        podcast = namesPodcast(record.getString("title")))))
            }
            search.broadcasts["tv"].orEmpty().take(12).forEachIndexed { index, station ->
                add(SearchHit(Origin.TV, Frame.LOGO, "${search.ticket}:tv:" + station.key, station.record.getString("title"),
                    station.record.optString("region"), index, station, null,
                    HitFacts(tags = listOfNotNull(station.record.optString("category").takeIf(String::isNotBlank)))))
            }
        }.distinctBy(SearchHit::key)
        // A later page lands under the grid already shown, so no card moves under the viewer.
        val (first, later) = hits.partition { it.target !is JSONObject || it.frame == Frame.ROUND || it.position < search.firstVideos }
        val found = rankHits(first, search.text) + later
        val filter = searchFilter()
        // Ask only while the viewer filters by sponsorship, and hold a video back until its answer lands.
        val reads = sponsorLookups && (Kind.SPONSORED in filter.kinds || Kind.OTHER in filter.kinds)
        fun awaited(hit: SearchHit) = reads && hit.origin == Origin.VIDEOS && hit.frame == Frame.WIDE &&
            (hit.target as JSONObject).getString("id") !in search.sponsored
        for (hit in found.filter(::awaited)) {
            val id = (hit.target as JSONObject).getString("id")
            if (!search.sponsorAsked.add(id)) continue
            community.sponsored(id, dropped = {
                search.sponsorAsked -= id
                showHits(search)
            }) { answer ->
                search.sponsored[id] = answer
                showHits(search)
            }
        }
        val checking = search.sponsorAsked.size > search.sponsored.size
        val ranked = found.filter { filter.accepts(it) && !awaited(it) }
        foundHits = found
        finder.filters(filterMenus(found))
        val failed = search.failedServices().map(::message) +
            listOfNotNull(message(R.string.streams_twitch).takeIf { "twitch" in search.broadcastFailures },
                message(R.string.live_tv).takeIf { "tv" in search.broadcastFailures })
        val searching = search.searching || (reads && checking)
        val label = when {
            ranked.isEmpty() && found.isNotEmpty() && !searching -> message(R.string.find_filtered_empty)
            failed.isNotEmpty() && !searching -> getString(R.string.find_unavailable, failed.joinToString(", "))
            ranked.isNotEmpty() || searching -> null
            search.feedback() == R.string.find_offline && search.broadcasts.values.all { it.isEmpty() } -> message(R.string.find_offline)
            else -> message(R.string.find_empty)
        }
        finder.results(ranked, label, ranked.isEmpty() && !searching && failed.isNotEmpty(), searching)
        if (enterOnArrival && ranked.isNotEmpty()) {
            enterOnArrival = false
            finder.enterResults()
        }
        if (!search.topUpAsked && search.firstVideos in 1 until 12 && pageHits()) search.topUpAsked = true
    }

    // screen: docs/screens/tv-search.screen.md#filters
    private var filterPicks = emptyMap<String, Set<String>>()
    private var foundHits = emptyList<SearchHit>()
    private val sponsorLookups get() = preferences?.optBoolean("sponsorblock") == true

    private fun searchFilter(): SearchFilter {
        fun picks(menu: String) = filterPicks[menu].orEmpty()
        return SearchFilter(picks("origin").map(Origin::valueOf).toSet(), picks("tags"), picks("channels"),
            picks("length").map(String::toInt).toSet(), picks("age").map(String::toInt).toSet(), picks("kind").map(Kind::valueOf).toSet())
    }

    private fun pickFilter(menu: String, chosen: Set<String>) {
        filterPicks = if (chosen.isEmpty()) filterPicks - menu else filterPicks + (menu to chosen)
        finder.filters(filterMenus(foundHits))
        page?.let(::showHits)
    }

    // screen: docs/screens/tv-search.screen.md#filters
    /** Tags and channels list what the unfiltered results name, in the order they appear. */
    private fun filterMenus(found: List<SearchHit>): List<FilterMenu> {
        fun menu(id: String, label: Int, choices: List<Pair<String, String>>) =
            FilterMenu(id, getString(label), choices, filterPicks[id].orEmpty())
        fun named(values: List<String>) = values.filter(String::isNotBlank).distinct().take(40).map { it to it }
        val minutes = listOf(10, 15, 25, 35, 45)
        val lengths = listOf(getString(R.string.find_duration_under)) +
            minutes.zipWithNext { from, to -> getString(R.string.find_duration_minutes, from.toString(), to.toString()) } +
            listOf(getString(R.string.find_duration_hour), getString(R.string.find_duration_hours, "1", "2"),
                getString(R.string.find_duration_hours, "2", "3"), getString(R.string.find_duration_long))
        val ages = listOf(R.string.find_uploaded_day, R.string.find_uploaded_week, R.string.find_uploaded_month,
            R.string.find_uploaded_year, R.string.find_uploaded_older, R.string.find_uploaded_oldest)
        val kinds = listOfNotNull(Kind.MUSIC to R.string.music, Kind.PODCAST to R.string.find_kind_podcast,
            (Kind.SPONSORED to R.string.find_kind_sponsored).takeIf { sponsorLookups }, Kind.OTHER to R.string.find_kind_other)
        return listOf(
            menu("origin", R.string.find_origin, listOf(Origin.LIBRARY to R.string.library, Origin.VIDEOS to R.string.channel_videos,
                Origin.LIVE to R.string.live, Origin.TV to R.string.live_tv).map { (origin, label) -> origin.name to getString(label) }),
            menu("tags", R.string.find_tags, named(found.flatMap { it.facts.tags })),
            menu("channels", R.string.find_by_channel, named(found.mapNotNull { it.facts.channel })),
            menu("length", R.string.find_duration, lengths.mapIndexed { index, label -> index.toString() to label }),
            menu("age", R.string.find_uploaded, ages.mapIndexed { index, label -> index.toString() to getString(label) }),
            menu("kind", R.string.find_kind, kinds.map { (kind, label) -> kind.name to getString(label) })
        )
    }

    // screen: docs/screens/tv-search.screen.md#data
    private fun pageHits(): Boolean {
        val search = page ?: return false
        if (!finder.visible || channelPage != null || !moreAvailable || busy || videoLayer != null) return false
        submit(5, sections.lastIndex)
        return true
    }

    // spec: docs/specs/tv-library.spec.md#browse
    private fun finderArt(hit: SearchHit, width: Int, needed: () -> Boolean, publish: (android.graphics.Bitmap?) -> Unit) {
        val ticket = request
        fun current() = needed() && ticket == request && !isDestroyed
        fun deliver(image: android.graphics.Bitmap?) = runOnUiThread { if (current()) publish(image) }
        when (val target = hit.target) {
            is SearchChoice -> {
                val payload = JSONObject().put("action", "artwork").put("owner", owner).put("term", "")
                    .put("provider", target.provider).put("index", target.index).put("query", page?.ticket).toString()
                libraryThread.execute {
                    if (!current()) return@execute
                    val plan = JSONObject(library(filesDir.absolutePath, "", payload))
                    if (plan.has("cover")) artwork.execute { deliver(loadCardImage(plan, current = ::current)) }
                }
            }
            is HomeLiveCard -> {
                val url = target.record.optString("image")
                if (url.isBlank()) return
                if (target.station) liveTv.logo(url) { if (current()) publish(it) }
                else homeArt.preview(url) { if (current()) publish(it) }
            }
            is JSONObject -> {
                val url = target.optString("image")
                if (url.isBlank()) return
                artwork.execute {
                    if (current()) deliver(thumbnail(url)?.takeIf { current() }?.let { videoBitmap(it, width.coerceIn(1, 640)) })
                }
            }
        }
    }

    // screen: docs/screens/tv-search.screen.md#behaviours
    private fun openHit(hit: SearchHit) {
        val search = page ?: return
        if (libraryBusy || search.ticket != request) return
        when (val target = hit.target) {
            is SearchChoice -> {
                val index = rendered.indexOfFirst { target in it }
                if (index < 0) return
                selected = tabs + index
                activateSearch(index)
            }
            is HomeLiveCard -> if (target.station) liveTv.tune("", target.key) else watchStream(target.record)
            is JSONObject -> if (hit.frame == Frame.ROUND) {
                val action = Action(47, -1, request, target.getString("id"), owner)
                openingChannel = action
                actions.offer(action)
                notifyViewer(R.string.yt_check)
            } else {
                val index = controls.indexOfFirst { it.tag == target.getString("id") }
                if (index < tabs) return
                selected = index
                playVideo(index - tabs)
            }
        }
    }

    private fun pollResults(search: SearchPage, action: String, shelf: String? = null) {
        if (search.ticket != request || !combined) return
        val input = JSONObject().put("shelf", shelf)
        if (shelf == "mixed") {
            for (key in listOf("resume", "recent")) input.put(key, visibleCategories.any { !it.library && it.key == key })
        }
        searchRequest(action, search.ticket, input) { result ->
            if (search.library(result)) renderSearch(search)
            if (search.pending) status.postDelayed({ pollResults(search, "pollSearch") }, POLL_MS)
        }
    }

    private fun sourceName(choice: SearchChoice) =
        message(if (choice.provider == "plex") R.string.plex else R.string.jellyfin)

    // screen: docs/screens/tv-home.screen.md#for-you
    // screen: docs/screens/tv-home.screen.md#getting-started-and-recovery
    private enum class HomeAction(val label: Int) {
        RETRY(R.string.retry), SERVICES(R.string.connected_services), YOUTUBE(R.string.youtube), PLEX(R.string.plex),
        JELLYFIN(R.string.jellyfin), SEARCH(R.string.find)
    }

    private fun showSetup(title: Int, detail: Int, choices: List<HomeAction>) {
        status.text = ""
        val labels = choices.map { if (active == 1) R.string.connect else it.label }
        val buttons = setup.show(title, detail, labels, scale)
        buttons.forEachIndexed { index, button ->
            button.tag = choices[index]
            button.setOnClickListener { send(-1, tabs + index) }
        }
        controls = controls.take(tabs) + buttons
    }

    private fun showHomeActions(grid: GridLayout, feedback: Int?) {
        val choices = when (feedback) {
            R.string.find_failed -> listOf(HomeAction.RETRY)
            R.string.find_offline -> return if (catalog != null) {
                showSetup(R.string.setup_library, R.string.setup_servers, listOf(HomeAction.SERVICES))
            } else {
                showSetup(R.string.setup_home, R.string.setup_media,
                    listOf(HomeAction.YOUTUBE, HomeAction.PLEX, HomeAction.JELLYFIN))
            }
            R.string.find_empty -> listOf(HomeAction.SEARCH)
            else -> return
        }
        controls = controls.take(tabs) + choices.mapIndexed { index, action ->
            val button = layoutInflater.inflate(R.layout.video, grid, false) as Button
            button.tag = action
            button.text = message(action.label)
            button.textSize = 17f
            button.gravity = android.view.Gravity.CENTER
            button.setOnClickListener { send(-1, tabs + index) }
            addCard(grid, button)
            button
        }
    }

    private var boundPage: SearchPage? = null
    private var boundVideos: JSONObject? = null
    private var coveredVideos = emptySet<String>()

    // screen: docs/screens/tv-home.screen.md#for-you
    private fun liveButton(grid: GridLayout, live: HomeLiveCard) = homeButtons.getOrPut(live.identity) {
        val card = layoutInflater.inflate(R.layout.video, grid, false) as Button
        card.maxLines = 2
        card.setTag(R.id.browse_shelf, live.shelf)
        card.setTag(R.id.duration_label, VideoOverlay(message(R.string.live), true, 0))
        addCard(grid, card, attach = false)
        card
    }

    private fun insertHomeLive(grid: GridLayout, previous: List<Button>, cards: List<HomeLiveCard>) {
        val buttons = cards.map { live ->
            val card = liveButton(grid, live)
            card.tag = live
            card.text = live.record.getString("title")
            card.setTag(R.id.kicker, if (live.station) live.shelf.title else live.record.optString("author"))
            card
        }
        val lead = previous.firstOrNull()?.tag as? HomeLiveCard
        val first = controls.getOrNull(tabs)?.getTag(R.id.browse_shelf)
        val offset = if (lead != null || first == null) 0 else
            controls.drop(tabs).takeWhile { it.getTag(R.id.browse_shelf) == first }.size
        // Channel groups keep creation order. Their shelves share one rank, so card order decides.
        controls = controls.take(tabs + offset) + buttons + controls.drop(tabs + offset)
        rendered = rendered.take(offset) + List(buttons.size) { emptyList<SearchChoice>() } + rendered.drop(offset)
        for (index in tabs + offset until controls.size) controls[index].setOnClickListener { send(-1, index) }
    }

    private fun arrangeHome(first: SearchChoice?, videoFirst: Boolean = false) {
        val local = controls.drop(tabs).take(rendered.size)
        val videos = controls.drop(tabs + local.size)
        val order = homeOrder(rendered, videos.size, first, grouped = active == 0, videoFirst = videoFirst)
        val stream = videos.iterator()
        val ordered = order.map { if (it == null) stream.next() else local[it] }
        val sources = order.map { if (it == null) emptyList() else rendered[it] }
        ordered.forEachIndexed { i, card ->
            card.setOnClickListener { send(-1, tabs + i) }
        }
        rendered = sources
        controls = controls.take(tabs) + ordered
    }

    // screen: docs/screens/tv-home.screen.md#for-you
    private fun attachHomeBatch(grid: GridLayout, anchor: Int) {
        if (shelves.enabled || setup.view.visibility == View.VISIBLE) return
        val end = homeBatch(controls.size - tabs, grid.columnCount, grid.childCount, anchor)
        for (i in grid.childCount until end) grid.addView(controls[tabs + i])
    }

    // screen: docs/screens/youtube-home.screen.md
    private class ArtworkRequest(val ticket: Long) {
        @Volatile var cancelled = false
    }

    // The next Home row can finish decoding before its first layout pass.
    private fun ownsCard(grid: GridLayout, card: Button) =
        card.parent === grid || ((active == 0 || shelves.enabled) && card in pictured && (videoWindow != null || card in controls))

    private data class VideoOverlay(val clock: String?, val live: Boolean, val watched: Int)

    private fun loadVideoArt(grid: GridLayout, button: Button, id: String, mark: ArtworkRequest) {
        fun bind(image: android.graphics.Bitmap) {
            val width = thumbnailWidth(grid)
            val overlay = button.getTag(R.id.duration_label) as? VideoOverlay
            val drawable = TileArt(resources, image, viewerPrimary(), progress = (overlay?.watched ?: 0) / 100f,
                duration = overlay?.clock, live = overlay?.live == true, youtube = true)
            drawable.magnification = button.scaleX.coerceAtLeast(1f)
            drawable.setBounds(0, 0, width, libraryArt.height(width))
            button.setCompoundDrawables(null, drawable, null, null)
        }
        fun current() = !mark.cancelled && mark.ticket == request
        // screen: docs/screens/youtube-home.screen.md#behaviours
        val video = button.getTag(R.id.duration_label) as? VideoOverlay
        val middle = video?.let { youtubeMiddleFrame(id, dearrow, it.live) }
        if (middle != null) {
            community.replace(id, ::current) { title, image ->
                if (current() && ownsCard(grid, button)) {
                    if (title != null) {
                        videoWindow?.let { feed -> feed.indexOf(button)?.let { feed.entries[it].replacement = title } }
                        button.text = if (active == 3) message(R.string.youtube) + "\n" + title else title
                        (button as? YouTubeCard)?.describe(button.text, video?.clock)
                    }
                    if (image != null) {
                        button.setTag(R.id.community_frame, true)
                        bind(image)
                    }
                    if (active == 0 && button === featuredCard()) feature()
                }
            }
        }
        val original = button.getTag(R.id.thumbnail_address) as? String
        val limit = if (videoWindow == null) 640 else thumbnailWidth(grid).coerceIn(1, 640)
        artwork.execute {
            fun decode(url: String?): android.graphics.Bitmap? {
                if (url.isNullOrEmpty() || !current()) return null
                val bytes = thumbnail(url) ?: return null
                if (!current()) return null
                return videoBitmap(bytes, limit)?.let(::framedVideo)
            }
            val image = decode(middle) ?: decode(original)
            if (image == null) {
                runOnUiThread { missingArtwork(button, mark) }
                return@execute
            }
            runOnUiThread {
                if (current() && ownsCard(grid, button) && button.getTag(R.id.community_frame) == null) {
                    bind(image)
                    if (active == 0 && button === featuredCard()) feature()
                }
            }
        }
    }

    // spec: docs/specs/tv-library.spec.md#browse
    private val pictured = mutableSetOf<Button>()

    // spec: docs/specs/youtube-source.spec.md#video-tile-labels
    // History tiles can omit the date. Only request one missing credit at a time, after focus settles.
    private var creditAction: Action? = null
    private var playingLabels: RecordingLabels? = null
    private val fillCredits = Runnable {
        if (!starts.resumed || !signedIn || creditAction != null || isDestroyed) return@Runnable
        val id = if (videoLayer != null) {
            if (playingLabels == null) return@Runnable
            youtubePlaying ?: return@Runnable
        } else {
            val bounds = android.graphics.Rect()
            val card = pictured.asSequence().filterIsInstance<YouTubeCard>()
                .filter { !it.requestedCredit && it.labels?.incomplete == true && it.getLocalVisibleRect(bounds) }
                .maxByOrNull { if (it.hasFocus()) 1 else 0 } ?: return@Runnable
            videoWindow?.let { feed -> feed.indexOf(card)?.let { feed.entries[it].creditRequested = true } }
            card.requestedCredit = true
            card.tag as String
        }
        val action = Action(46, -1, request, id, owner, background = true)
        creditAction = action
        actions.offer(action)
    }

    private fun scheduleCredits() {
        status.removeCallbacks(fillCredits)
        status.postDelayed(fillCredits, 180)
    }

    private fun receiveCredit(action: Action, result: JSONObject) {
        if (creditAction !== action) return
        creditAction = null
        if (action.generation != request) return
        val extra = result.recordingLabels()
        val separator = getString(R.string.metadata_separator)
        if (action.term == youtubePlaying) {
            val labels = playingLabels?.fill(extra)
            playingLabels = null
            if (labels != null && extra.channel != null) videoLayer?.findViewById<TextView>(R.id.videoMeta)?.apply {
                text = labels.playback(separator)
                visibility = View.VISIBLE
            }
        }
        if (extra.channel != null) videoWindow?.entries?.forEach { entry ->
            if (entry.id == action.term) {
                val labels = entry.video.recordingLabels().fill(extra)
                entry.video.put("channel", labels.channel).put("published", labels.age).put("views", labels.views)
            }
        }
        if (extra.channel != null) for (card in pictured) {
            if (card !is YouTubeCard || card.tag != action.term) continue
            val labels = card.labels?.fill(extra) ?: continue
            val clock = (card.getTag(R.id.duration_label) as? VideoOverlay)?.clock
            card.labels = labels
            card.describe(card.text, clock)
            card.setTag(R.id.kicker, labels.channel)
            card.setTag(R.id.videoMeta, labels.playback(separator))
            card.setTag(R.id.byline, labels.byline(separator, clock))
            if (active == 0 && card === featuredCard()) feature()
            if (card.hasFocus()) rail.describe(card)
        }
        scheduleCredits()
    }

    private fun loadNearby(anchor: Int = selected - tabs) {
        if (!combined && active != 2 && active != 1) return
        if (videoWindow != null && (videoLayer != null || channelPage != null || playbackChannel != null)) return
        scheduleCredits()
        val grid = findViewById<GridLayout>(R.id.grid)
        val width = grid.columnCount
        val ticket = request
        val range = if (shelves.enabled) shelves.nearby(if (anchor < 0) shelves.lead else anchor, width)
            else nearbyRows(controlCount - tabs, anchor, width).toList()
        videoWindow?.display(range, selected - tabs)
        // Touch scrolling may report a neighbouring row while the focused card is still visible.
        val visible = range.mapNotNull { controlAt(tabs + it) }
        val focused = controlAt(selected)
        pictured.removeIf { card ->
            val mark = card.getTag(R.id.feature_art) as? ArtworkRequest
            if ((card === focused || card in visible) && (mark?.ticket == ticket || card.compoundDrawables[1] is TileArt)) false else {
                mark?.cancelled = true
                if (width != 1) reserveArtwork(grid, card)
                card.setTag(R.id.feature_art, null)
                card.setTag(R.id.community_frame, null)
                true
            }
        }
        // Shelf indices follow arrival, not visual order. Keep the focused strip first.
        val ordered = if (shelves.enabled) range else range.sortedBy { kotlin.math.abs(it / width - maxOf(0, anchor) / width) }
        for (index in ordered) {
            val card = controlAt(index + tabs) ?: continue
            if (card.tag is HomeAction || card.id == R.id.more || card.getTag(R.id.library_section) != null || card.getTag(R.id.feature_art) != null) continue
            val video = card.tag as? String
            val mark = ArtworkRequest(ticket)
            val live = card.tag as? HomeLiveCard
            if (live != null) {
                pictured.add(card)
                card.setTag(R.id.feature_art, mark)
                val url = live.record.optString("image")
                if (url.isBlank()) continue
                fun show(image: android.graphics.Bitmap?) {
                    if (image == null || mark.cancelled || request != ticket || !ownsCard(grid, card)) return
                    val size = thumbnailWidth(grid)
                    val label = liveBadge.label(live.record.opt("views") as? String, live.record.optLong("viewers", -1))
                    val tile = TileArt(resources, image, viewerPrimary(), duration = label, live = true)
                    tile.setBounds(0, 0, size, libraryArt.height(size))
                    card.setCompoundDrawables(null, tile, null, null)
                    if (card === featuredCard()) feature()
                }
                if (live.station) liveTv.logo(url, ::show) else homeArt.preview(url, ::show)
                continue
            }
            if (video != null) {
                pictured.add(card)
                card.setTag(R.id.feature_art, mark)
                loadVideoArt(grid, card, video, mark)
                continue
            }
            val choice = if (combined) rendered.getOrNull(index)?.firstOrNull() ?: continue
                else SearchChoice(provider, index)
            val home = active == 0
            val matches = if (home) rendered[index] else listOf(choice)
            val single = active == 2 || (home && matches.size == 1)
            pictured.add(card)
            card.setTag(R.id.feature_art, mark)
            val payload = JSONObject().put("action", "artwork").put("owner", owner).put("term", "")
                .put("provider", choice.provider).put("index", choice.index)
            if (combined) payload.put("query", page?.ticket)
            libraryThread.execute {
                if (mark.cancelled || ticket != request) return@execute
                val plans = matches.map { source ->
                    if (mark.cancelled || ticket != request) return@execute
                    payload.put("provider", source.provider).put("index", source.index)
                    JSONObject(library(filesDir.absolutePath, "", payload.toString()))
                }
                val plan = plans.first()
                if (mark.cancelled || ticket != request) return@execute
                runOnUiThread enqueue@{
                    if (ticket != request || card.getTag(R.id.feature_art) !== mark || isDestroyed) return@enqueue
                    val fields = plan.optJSONObject("details")
                    if (fields != null) card.setTag(R.id.detail_summary, fields)
                    if (active == 2 && previewCard === card) describeLibraryTitle(card)
                    val duration = fields?.optLong("seconds") ?: 0
                    val resume = fields?.optLong("resume") ?: 0
                    val timed = single && fields?.optBoolean("playable") == true && duration > 0
                    val progress = if (timed && resume in 1 until duration) resume.toFloat() / duration else 0f
                    if (timed) {
                        val elapsed = android.text.format.DateUtils.formatElapsedTime(if (progress > 0) duration - resume else duration)
                        card.setTag(R.id.byline, if (progress > 0) getString(R.string.time_left, elapsed) else elapsed)
                        if (active == 0 && card === featuredCard()) feature()
                    }
                    if (plans.none { it.has("cover") }) return@enqueue missingArtwork(card, mark)
                    val sleeve = findViewById<android.widget.ImageView>(R.id.album_sleeve)
                    if (width == 1 && (index != anchor.coerceAtLeast(0) || sleeve.drawable != null)) return@enqueue
                    val poster = active == 2 && libraryArt == LibraryArt.POSTER
                    val landscape = active == 2 && libraryArt == LibraryArt.STILL &&
                        card.getTag(R.id.library_media) == "title"
                    artwork.execute image@{
                        if (mark.cancelled || ticket != request) return@image
                        fun current() = !mark.cancelled && ticket == request
                        val bitmap = if (home) {
                            homeStill(plans, null, ::current)?.let(::homeThumbnail)
                        } else loadCardImage(plan, landscape = landscape, current = ::current)
                        if (!current()) return@image
                        if (bitmap == null) {
                            runOnUiThread { missingArtwork(card, mark) }
                            return@image
                        }
                        val sample = when {
                            poster -> diffuse(bitmap, 16)
                            home -> diffuse(bitmap)
                            else -> null
                        }
                        val underlay = if (home && sample != null) diffuse(sample, 16) else null
                        runOnUiThread {
                            if (ticket != request || !ownsCard(grid, card) || card.getTag(R.id.feature_art) !== mark || isDestroyed) return@runOnUiThread
                            if (width == 1) {
                                sleeve.setImageBitmap(bitmap)
                                return@runOnUiThread
                            }
                            val artWidth = thumbnailWidth(grid)
                            val clock = if (timed && bitmap.width > bitmap.height)
                                android.text.format.DateUtils.formatElapsedTime(duration) else null
                            val drawable = TileArt(resources, bitmap, viewerPrimary(), sample, progress, duration = clock, underlay = underlay)
                            drawable.magnification = card.scaleX.coerceAtLeast(1f)
                            drawable.setBounds(0, 0, artWidth, libraryArt.height(artWidth))
                            card.setCompoundDrawables(null, drawable, null, null)
                            if (poster && parentStill == null && previewCard === card && previewState == PreviewState.PENDING) libraryPreview?.pending(sample)
                            if (active == 0 && card === featuredCard()) feature()
                        }
                    }
                }
            }
        }
    }

    private fun renderSearch(search: SearchPage) {
        if (catalog != null) return
        if (videoLayer != null || libraryBusy || search.ticket != request || !combined) return
        // Keep the loading layout until a channel can no longer preempt the preferred library shelf.
        if (active == 0 && boundPage !== search && !search.readyForHome(shelfOrder(preferences, "home"))) return
        val liveCards = homeLive?.cards(search.videos?.optJSONArray("videos")).orEmpty()
        if (boundPage === search && setup.view.visibility == View.VISIBLE && liveCards.isEmpty() &&
            search.feedback() == R.string.find_offline) return
        val covered = liveCards.filterNot { it.station }.flatMap { listOf(it.record) + it.alternatives }
            .mapNotNull { it.opt("video") as? String }.toSet()
        if (liveCards.isNotEmpty() || search.rows.isNotEmpty() || (search.videos?.optJSONArray("videos")?.length() ?: 0) > 0 ||
            search.feedback() != R.string.find_pending) loaded()
        val previous = if (boundPage === search) controls.drop(tabs) else emptyList()
        val reusable = previous.mapIndexedNotNull { index, card ->
            rendered.getOrNull(index)?.takeIf { it.isNotEmpty() }?.let { it to card }
        }.toMap()
        val first = if (previous.isEmpty()) null else rendered.firstOrNull()?.firstOrNull()
        val old = rendered.getOrNull(selected - tabs)?.firstOrNull()
        val held = pressedCard?.takeIf { it === controlAt(selected) }
        val previousTicket = boundPage?.ticket
        val previousAction = controlAt(selected)?.tag as? HomeAction
        val video = controlAt(selected)?.tag as? String
        val videoShelf = shelves.key(selected - tabs)
        val liveFocus = controlAt(selected)?.tag as? HomeLiveCard
        val focusedAction = featureActions.focusedChild
        val grid = findViewById<GridLayout>(R.id.grid)
        controlAt(selected)?.isSelected = false
        rail.clear()
        shelves.detach()
        grid.removeAllViews()
        setup.hide()
        rendered = search.rows.indices.map { search.choices(it) }
        controls = controls.take(tabs) + search.rows.mapIndexed { i, row ->
            reusable[rendered[i]]?.let { card ->
                card.setOnClickListener { send(-1, i + tabs) }
                if (active != 0) grid.addView(card)
                return@mapIndexed card
            }
            val card = layoutInflater.inflate(R.layout.video, grid, false) as Button
            card.maxLines = 3
            card.setTag(R.id.detail_summary, JSONObject().put("playable", row.getBoolean("playable")).put("summary", row.optString("summary")))
            card.setTag(R.id.kicker, row.getString("detail"))
            val sources = rendered[i].joinToString(getString(R.string.metadata_separator)) { sourceName(it) }
            val detail = row.getString("detail").replace(" · ", getString(R.string.metadata_separator))
            val title = row.getString("title")
            card.setTag(R.id.detail_title, title)
            card.setTag(R.id.detail_context_labels, "$detail\n$sources")
            if (active == 0) {
                card.maxLines = 2
                card.text = title
            } else card.text = "$sources\n$title\n$detail"
            card.setOnClickListener { send(-1, i + tabs) }
            addCard(grid, card, attach = active != 0)
            card
        }
        search.videos?.let { result ->
            if (boundPage === search && boundVideos === result && covered == coveredVideos) {
                val offset = controls.size
                val videos = previous.filter { it.tag is String }
                videos.forEachIndexed { index, button ->
                    button.setOnClickListener { send(-1, offset + index) }
                    if (active != 0) grid.addView(button)
                }
                controls = controls + videos
            } else if (covered.isEmpty()) bindVideos(result, false) else {
                val source = result.getJSONArray("videos")
                val visible = org.json.JSONArray()
                for (i in 0 until source.length()) {
                    val tile = source.getJSONObject(i)
                    if (tile.getString("id") !in covered) visible.put(tile)
                }
                bindVideos(JSONObject().put("videos", visible), false)
            }
        }
        boundPage = search
        boundVideos = search.videos
        coveredVideos = covered
        if (active == 0) {
            if (controls.size > tabs || liveCards.isNotEmpty()) {
                search.rows.forEachIndexed { index, row ->
                    val key = row.optString("shelf", "resume")
                    val title = when (key) {
                        "recent" -> message(R.string.recent)
                        "resume" -> message(R.string.resume)
                        else -> ""
                    }
                    controls[tabs + index].setTag(R.id.browse_shelf, Shelf("library:$key", title))
                }
                arrangeHome(first, videoFirst = previous.firstOrNull()?.tag is String)
                if (liveCards.isNotEmpty()) insertHomeLive(grid, previous, liveCards)
                mountShelves()
            } else arrangeHome(first)
            if (controls.size == tabs) showHomeActions(grid, search.feedback())
        } else if (controls.size == tabs && search.feedback() == R.string.find_failed) {
            showHomeActions(grid, R.string.find_failed)
        }
        selected = when {
            search.followHomeLead && focusedAction != null && shelves.enabled -> tabs + shelves.lead
            previousAction != null -> controls.indexOfFirst { it.tag == previousAction }.takeIf { it >= tabs } ?: activeTab
            liveFocus != null -> controls.indexOfFirst { button ->
                val card = button.tag as? HomeLiveCard
                if (liveFocus.station) card?.identity == liveFocus.identity
                else card?.contains(liveFocus.key) == true || (button.tag is String && "youtube:" + button.tag == liveFocus.key)
            }
                .takeIf { it >= tabs } ?: activeTab
            old != null -> rendered.indexOfFirst { old in it }.takeIf { it >= 0 }?.plus(tabs) ?: activeTab
            video != null -> controls.indexOfFirst {
                (it.tag == video && (it.getTag(R.id.browse_shelf) as? Shelf)?.key == videoShelf) ||
                    (it.tag as? HomeLiveCard)?.contains("youtube:$video") == true
            }.takeIf { it >= tabs } ?: activeTab
            selected < tabs -> selected
            else -> activeTab
        }
        showReturn?.takeIf { it.first == search.ticket }?.let { (_, target) ->
            val match = controls.indices.firstOrNull { index ->
                val card = controls[index]
                index >= tabs && card.tag !is String && card.getTag(R.id.detail_title) == target.title &&
                    card.getTag(R.id.kicker) == target.detail && shelves.key(index - tabs) == target.shelf
            }
            if (match != null) selected = match
            if (match != null || !search.pending) showReturn = null
        }
        if (held != null && held !== controlAt(selected)) {
            if (continuesPress(previousTicket, search.ticket, old, rendered.getOrNull(selected - tabs))) {
                held.isPressed = false
                pressedCard = controls[selected]
                controls[selected].isPressed = true
            } else cancelPress()
        }
        if (active == 0 && setupReturn != null && search.feedback() != R.string.find_pending) {
            selected = controls.indexOfFirst { it.tag == setupReturn }.takeIf { it >= tabs } ?: selected
            setupReturn = null
        }
        if (active == 0 && (grid.childCount == 0 || shelves.enabled)) {
            attachHomeBatch(grid, selected - tabs)
            grid.post { if (active == 0 && selected >= tabs) alignHomeRow(grid) }
        }
        if (focusedAction != null && active == 0 && controls.size > tabs) {
            if (selected < tabs) selected = tabs + shelves.lead
            shelves.reveal(selected - tabs)
            focusedAction.requestFocusFromTouch()
        } else if (!sidebar.focused) {
            controls[selected].isSelected = true
            controls[selected].requestFocus()
        }
        if (active == 3) {
            status.text = ""
            showHits(search)
            return
        }
        loadNearby()
        if (active == 0) {
            feature()
            focusPrimary()
            status.text = if (liveCards.isNotEmpty()) "" else when (search.feedback()) {
                R.string.find_empty -> message(R.string.home_empty)
                R.string.find_pending -> if (controls.size == tabs) message(R.string.home_pending) else ""
                R.string.find_failed -> if (rendered.isEmpty()) message(R.string.find_failed) else ""
                else -> ""
            }
        }
        val failed = search.failedServices()
        val label = if (search.feedback() == R.string.find_failed && failed.isNotEmpty()) {
            getString(R.string.find_unavailable, failed.joinToString(", ") { message(it) })
        } else null
        if (active == 3) {
            status.text = listOfNotNull(search.text, label ?: search.feedback()?.let { message(it) }).joinToString(getString(R.string.metadata_separator))
        } else if (label != null) {
            status.text = if (rendered.isEmpty() || status.text.isEmpty()) label else getString(R.string.setting_summary, status.text, label)
        }
    }

    // screen: docs/screens/tv-search.screen.md#behaviours
    private fun reloadCollection() {
        catalog?.let { return browseCatalog(it, preview = sidebar.visible) }
        if (active != 3) return enterHome()
        findMedia(page?.text ?: return)
    }

    private fun activateSearch(index: Int, fromDetails: Boolean = false) {
        if (catalog != null && controls.getOrNull(tabs + index)?.tag !is HomeAction) {
            if (catalogLoading || libraryBusy) return
            if (controls.getOrNull(tabs + index)?.id == R.id.more) return browseCatalog(catalog ?: return, more = true)
            val row = catalogRow(index) ?: return
            if (row.optString("path").isNotBlank()) return openFolder(row)
        }
        if (libraryBusy) return
        // screen: docs/screens/tv-show.screen.md#behaviours
        if (active == 0 && catalog == null) {
            val row = catalogRow(index)
            if (row != null && row.optString("path").isNotBlank()) return openFolder(row)
        }
        if (catalog == null && !fromDetails && shelves.key(index) == "library:recent" &&
            (controlAt(index + tabs)?.getTag(R.id.detail_summary) as? JSONObject)?.optBoolean("playable") == true) {
            inspectCard()
            return
        }
        (controlAt(index + tabs)?.tag as? HomeLiveCard)?.let { live ->
            if (live.station) liveTv.tune(live.shelf.title, live.key)
            else if (live.alternatives.isEmpty()) watchStream(live.record)
            else {
                val ticket = request
                dialog = broadcastPicker(listOf(live.record) + live.alternatives, scale, { dialog = null }) { source ->
                    if (ticket == request) watchStream(source)
                }
            }
            return
        }
        val action = controlAt(index + tabs)?.tag as? HomeAction
        if (action != null) {
            when (action) {
                HomeAction.RETRY -> reloadCollection()
                HomeAction.SERVICES -> settings.connections(viewer, preferences)
                HomeAction.YOUTUBE -> { setupReturn = action; openFeed() }
                HomeAction.PLEX, HomeAction.JELLYFIN -> openLibrary(action == HomeAction.PLEX)
                HomeAction.SEARCH -> enterSearch()
            }
            return
        }
        val choices = rendered.getOrNull(index)
        if (choices.isNullOrEmpty()) { playVideo(index); return }
        if (catalog != null || choices.size == 1) openChoice(choices.first())
        else dialog = AlertDialog.Builder(this).setTitle(R.string.find_source)
            .choices(choices.map { sourceName(it) }.toTypedArray()) { _, choice -> openChoice(choices[choice]) }.show()
    }

    private fun openChoice(choice: SearchChoice, position: Long? = null, autoplay: Boolean = true, speed: Int = 100,
                           prior: SourceTracks? = null, shuffle: CatalogShuffle? = null) {
        if (page == null) return
        val session = java.util.UUID.randomUUID().toString()
        starts.invalidate()
        val operation = starts.generation
        val index = selected - tabs
        libraryBusy = true
        val collection = status.text
        if (position == null) status.text = message(R.string.library_busy)
        val data = JSONObject().put("provider", choice.provider).put("index", choice.index).put("session", session)
        searchRequest("open", request, data) { result ->
            // A cancelled switch can be followed by another open on the same page.
            if (!libraryBusy) return@searchRequest
            val kind = result.optString("kind")
            if (!starts.acceptsOpen(operation, position != null, kind == "page")) {
                if (position == null) {
                    libraryBusy = false
                    status.text = collection
                    page?.let { renderSearch(it) }
                }
                return@searchRequest
            }
            endChange()
            status.text = collection
            libraryBusy = false
            provider = choice.provider
            when (kind) {
                "page" -> { request++; page = null; resetGrid(); bindLibrary(result) }
                "play" -> {
                    if (position != null) result.put("position", position).put("autoplay", autoplay).put("speed", speed)
                    playVideo(index, result.put("session", session), prior = prior, shuffle = shuffle)
                }
                else -> status.text = message(R.string.library_error)
            }
        }
    }

    private external fun library(directory: String, device: String, message: String): String
    private val libraryThread = Executors.newSingleThreadExecutor()
    private var libraryBusy = false
    // screen: docs/screens/tv-home.screen.md#preferences
    private var preferences: JSONObject? = null
    // screen: docs/screens/tv-settings.screen.md#behaviours
    private fun readServices(done: (JSONObject) -> Unit) {
        val profile = owner
        val twitch = message(R.string.twitch_client_id)
        libraryThread.execute {
            val youtube = youtubeRegistration.settingsClientId()
            val payload = JSONObject().put("action", "services").put("term", "").put("owner", profile)
                .put("youtube", youtube)
                .put("youtubeDiscover", youtubeRegistration.allowsDiscovery())
                .put("twitch", twitch)
            val state = JSONObject(library(filesDir.absolutePath, "", payload.toString()))
            runOnUiThread {
                if (owner == profile && !isDestroyed) liveTv.sourceInfo { tv ->
                    done(state.put("source", tv.optString("source")).put("guide", tv.optBoolean("guide")))
                }
            }
        }
    }

    private fun manageTv(action: Int, customGuide: Boolean, done: () -> Unit) {
        if (action == R.string.source_guide) enterTv()
        else liveTv.manageSource(action, customGuide) {
            if (active == 6) enterHome()
            done()
        }
    }

    // screen: docs/screens/tv-screensaver.screen.md#lifecycle
    private val saver = Screensaver(this, { motion }, { getColor(ViewerColor.from(preferences).color) }) {
        val video = videoLayer
        if (video == null) liveTv.idleMedia
        else if (playbackState in listOf("failed", "ended")) null
        else IdleMedia(video.findViewById<TextView>(R.id.videoTitle).text, musicView != null,
            playbackState == "ready" && surface?.autoplay == false)
    }

    private val settings: ViewerSettings = ViewerSettings(this, { updates.manual() }, { openSystem(Intent(Settings.ACTION_SETTINGS)) },
        { profilePicker() }, { plex, forget -> openLibrary(plex, forget = forget, fromSettings = true) },
        { controlAt(selected)?.requestFocusFromTouch() }, libraryThread,
        readServices = ::readServices, manageTv = ::manageTv,
        renameViewer = ::renameViewer, clearSearches = ::clearSearches, youtube = ::youtubeService,
        changeChannel = { chooseYouTubeChannel(fromSettings = true) }, twitch = ::twitchService, remote = remote, saver = saver, save = ::storePreferences)

    // screen: docs/screens/tv-settings.screen.md#edit-profile
    private fun clearSearches(done: (Boolean) -> Unit) {
        val payload = JSONObject().put("action", "clearRecent").put("owner", owner).put("term", "").toString()
        libraryThread.execute {
            val result = JSONObject(library(filesDir.absolutePath, "", payload))
            runOnUiThread { done(result.optJSONArray("terms")?.length() == 0) }
        }
    }

    // screen: docs/screens/tv-settings.screen.md#edit-profile
    private fun renameViewer(name: String, done: (Boolean) -> Unit) {
        val profile = owner
        val payload = JSONObject().put("action", "rename").put("owner", profile).put("term", name).toString()
        libraryThread.execute {
            val result = JSONObject(library(filesDir.absolutePath, "", payload))
            runOnUiThread {
                if (owner != profile || isDestroyed) return@runOnUiThread
                val saved = result.optString("kind") == "renamed"
                if (saved) {
                    viewer = result.getString("name")
                    findViewById<TextView>(R.id.viewer_name).text = viewer
                }
                done(saved)
            }
        }
    }

    private fun storePreferences(next: JSONObject, done: (Boolean) -> Unit) {
        val profile = owner
        val payload = JSONObject().put("action", "preferences").put("owner", profile)
            .put("term", "").put("preferences", next).toString()
        libraryThread.execute {
            val result = JSONObject(library(filesDir.absolutePath, "", payload))
            runOnUiThread {
                if (owner != profile || isDestroyed) return@runOnUiThread
                val saved = result.optString("kind") == "saved"
                if (saved) {
                    val savedPreferences = result.getJSONObject("preferences")
                    val old = preferences
                    val reordered = old?.optJSONObject("shelf_orders")?.toString() != savedPreferences.optJSONObject("shelf_orders")?.toString()
                    if (reordered && active == 7) streamPage.order(shelfOrder(savedPreferences, "live"), true)
                    val resize = (reordered && shelves.enabled) || old?.optInt("scale") != savedPreferences.optInt("scale") ||
                        old.optInt("columns") != savedPreferences.optInt("columns")
                    val refresh = active == 0 && old?.optJSONArray("categories").toString() !=
                        savedPreferences.getJSONArray("categories").toString()
                    val grid = findViewById<GridLayout>(R.id.grid)
                    val attached = grid.childCount
                    if (resize) { shelves.detach(); grid.removeAllViews() }
                    applyPreferences(savedPreferences)
                    if (active == 6) liveTv.preferences()
                    if (refresh) enterHome()
                    else {
                        if (resize && videoWindow != null) remountVideos(grid)
                        else if (resize && setup.view.visibility != View.VISIBLE) {
                            val grouped = controls.getOrNull(tabs)?.getTag(R.id.browse_shelf) != null
                            controls.drop(tabs).forEachIndexed { index, card -> addCard(grid, card, !grouped && index < attached) }
                            if (grouped) mountShelves()
                            if (active == 0) attachHomeBatch(grid, selected - tabs)
                            loadNearby()
                        }
                        if (active == 0) feature()
                        if (active == 2) previewCard?.let(::describeLibraryTitle)
                    }
                }
                done(saved)
            }
        }
    }
    private val sizes = mutableMapOf<TextView, Float>()
    private val scale get() = (preferences?.optInt("scale", 100) ?: 100) / 100f

    private val glass get() = preferences?.optBoolean("liquid_glass", true) != false

    private fun applyPreferences(value: JSONObject) {
        preferences = value
        val accent = ViewerColor.from(value)
        theme.applyStyle(accent.style, true)
        refreshBackdrops()
        val palette = VisionAccent(this)
        setup.refresh(scale)
        findViewById<HomeBackdrop>(R.id.backdrop).accent(palette)
        findViewById<NavigationBar>(R.id.navigation).accent(palette)
        findViewById<TextView>(R.id.viewer_name).apply {
            text = viewer
            val side = (32 * resources.displayMetrics.density * scale).toInt()
            setCompoundDrawablesRelativeWithIntrinsicBounds(avatar(value.optInt("avatar", 0), accent.color, side), null, null, null)
        }
        findViewById<TextView>(R.id.nav_tip).setBackgroundResource(
            if (glass) R.drawable.player_label else R.drawable.player_label_solid)
        findViewById<Button>(R.id.feature_start).background = getDrawable(R.drawable.primary_action)
        for (tab in controls.take(tabs)) tab.background = getDrawable(R.drawable.navigation)
        for (card in videoWindow?.mounted?.values ?: controls.drop(tabs)) {
            (card.compoundDrawables[1] as? TileArt)?.accent(getColor(accent.color))
        }
        theme.applyStyle(if (glass) R.style.GlassSheets else R.style.SolidSheets, true)
        findViewById<NavigationBar>(R.id.navigation).glass = glass
        visibleCategories = homeEntries(categories(this, value)).map { it.value }.filter { it.visible }
        val grid = findViewById<GridLayout>(R.id.grid)
        sidebar.refresh(scale)
        if (grid.columnCount != 1) grid.columnCount = columns
        (grid.parent as android.widget.ScrollView).isSmoothScrollingEnabled = !value.getBoolean("reduced_motion")
        for (view in controls.take(tabs) + listOf(status, findViewById<TextView>(R.id.viewer_name), findViewById<TextView>(R.id.local_time), findViewById<TextView>(R.id.nav_tip), findViewById<TextView>(R.id.rail_title), findViewById<TextView>(R.id.rail_meta), findViewById<TextView>(R.id.byline), findViewById<TextView>(R.id.feature_start), findViewById<TextView>(R.id.feature_more), findViewById<TextView>(R.id.kicker))) {
            view.setTextSize(android.util.TypedValue.COMPLEX_UNIT_PX, sizes.getOrPut(view) { view.textSize } * scale)
        }
    }

    private var owner = 0L
    private var viewer = ""
    private var provider = ""
    private var pairing: ServicePairing? = null

    private fun focusLibrary() {
        controlAt(selected)?.isSelected = false
        active = 2
        selected = activeTab
        controls[selected].isSelected = true
        controls[selected].requestFocus()
    }

    private var choosingForYouTube = false
    // screen: docs/screens/livestreams.screen.md
    private var choosingForStreams = false

    // screen: docs/screens/tv-home.screen.md#for-you
    private var homeLive: HomeLive? = null
    private val homeArt = StreamsArt { motion }
    private val homeButtons = mutableMapOf<Pair<String, String>, Button>()

    // Prepare large groups in frame-sized batches before merging them with other providers.
    private fun prepareStations(feed: HomeLive, home: SearchPage, stations: List<HomeLiveCard>) {
        val grid = findViewById<GridLayout>(R.id.grid)
        val batch = ++feed.revision
        fun prepare(start: Int) {
            if (homeLive !== feed || batch != feed.revision || home.ticket != request || isDestroyed) return
            val end = minOf(start + columns, stations.size)
            for (index in start until end) liveButton(grid, stations[index])
            if (end < stations.size) grid.postOnAnimation { prepare(end) }
            else {
                feed.stations = stations
                homeButtons.keys.retainAll(feed.cards(home.videos?.optJSONArray("videos")).mapTo(mutableSetOf()) { it.identity })
                renderSearch(home)
            }
        }
        prepare(0)
    }

    private fun loadHomeLive(home: SearchPage, youtube: Boolean) {
        val feed = HomeLive(message(R.string.streams_history))
        homeLive = feed
        liveTv.home { stations ->
            if (homeLive === feed && home.ticket == request &&
                (stations.isNotEmpty() || feed.stations.isNotEmpty() || homeButtons.isNotEmpty())) {
                prepareStations(feed, home, stations)
            }
        }
        readRecent(home.ticket, youtube)
        status.postDelayed(returnCheck, RETURN_INTERVAL_MS)
    }

    private fun homeBroadcasts(feed: HomeLive, name: String, result: JSONObject) {
        if (homeLive !== feed || isDestroyed) return
        val before = feed.state.returns()
        feed.receive(name, result)
        if (before != feed.state.returns()) page?.let(::renderSearch)
    }

    private fun checkHomeReturns(feed: HomeLive) {
        val channels = feed.state.recent.filter { it.startsWith("twitch:") }.joinToString(",") { it.substringAfter(':') }
        if (channels.isNotEmpty()) twitchAccount.restore(owner) { status ->
            if (homeLive !== feed) return@restore
            if (status == TwitchStatus.CONNECTED) twitchAccount.read("recent", channels) {
                homeBroadcasts(feed, "recent", it)
            } else homeBroadcasts(feed, "recent", JSONObject())
        }
        if ("history" in feed.state.feeds && (feed.state.recent.any { it.startsWith("youtube:") } ||
            !feed.state.feeds["history"].isNullOrEmpty())) {
            actions.offer(Action(41, 0, request, viewerId = owner, background = true))
        }
    }
    private var twitchConnected = false
    private var streamPending = 0
    private var recentKeys = emptyList<String>()
    private val twitchAccount by lazy { TwitchAccount({ filesDir.absolutePath }, message(R.string.twitch_client_id)) }
    private val streamPage by lazy {
        StreamsPage(this, { scale }, { motion }, ::focusTv, ::refreshStreams, ::pairTwitch,
            ::streamCategory, ::watchStream, { preferences?.optInt("columns", 5) ?: 5 }, ::streamSignIn, { rememberStream(remove = it) },
            ::prepareBroadcast)
    }

    private fun selectStreams() {
        if (owner == 0L) profilePicker(forStreams = true) else enterStreams()
    }

    private fun enterStreams() {
        libraryBusy = false
        controlAt(selected)?.isSelected = false
        resetGrid()
        active = 7
        twitchConnected = false
        recentKeys = emptyList()
        streamPage.order(shelfOrder(preferences, "live"), false)
        streamPage.open(false)
        status.postDelayed(returnCheck, RETURN_INTERVAL_MS)
        refreshStreams()
    }

    private fun refreshStreams() {
        val ticket = ++request
        streamPending = 2
        readRecent(ticket)
        startAccount()
        actions.offer(Action(41, 0, ticket, viewerId = owner))
        twitchAccount.restore(owner) { connected ->
            if (active != 7 || ticket != request) return@restore
            twitchConnected = connected == TwitchStatus.CONNECTED
            streamPage.sources(twitchConnected, signedIn)
            if (twitchConnected) {
                streamPending += 3
                recentChannels(ticket)
                for (section in listOf("following", "popular", "categories")) {
                    twitchAccount.read(section) { result ->
                        if (active == 7 && ticket == request) {
                            publishStreams(section, result)
                            streamsSettled()
                        }
                    }
                }
            } else if (connected == TwitchStatus.UNAVAILABLE) streamPage.submit("following", emptyList(), true)
            else if (connected == TwitchStatus.PUBLIC_CLIENT_REQUIRED) notifyViewer(R.string.streams_public_client)
            streamsSettled()
        }
    }

    private fun streamsSettled() {
        if (--streamPending == 0) streamPage.finish()
    }

    private fun publishStreams(section: String, result: JSONObject) {
        val rows = result.optJSONArray("rows")
        streamPage.submit(section, if (rows == null) emptyList() else List(rows.length()) { rows.getJSONObject(it) },
            error = rows == null)
    }

    private fun streamYouTube(kind: Int, result: JSONObject) {
        val absent = result.optBoolean("signIn") || result.optBoolean("unpaired")
        if (absent || result.has("rows")) {
            signedIn = !absent
            streamPage.sources(twitchConnected, signedIn)
        }
        if (kind == 41) {
            if (!absent) {
                streamPending += 2
                actions.offer(Action(42, 0, request, viewerId = owner))
                actions.offer(Action(43, 0, request, viewerId = owner))
            }
        }
        if (!absent) publishStreams(when (kind) {
            41 -> "youtube"
            42 -> "discovery"
            else -> "history"
        }, result)
        streamsSettled()
    }

    private var gameRequest = 0L
    // screen: docs/screens/livestreams.screen.md#data
    private fun readRecent(ticket: Long, homeYouTube: Boolean = false) {
        val profile = owner.toString()
        worker.execute {
            val store = getSharedPreferences("live_returns", MODE_PRIVATE)
            val saved = store.getString(profile, "").orEmpty()
            val hidden = store.getStringSet("hidden:$profile", emptySet()).orEmpty()
            val keys = saved.split(',').filter { it.isNotEmpty() }.take(50)
            runOnUiThread {
                if (active == 0 && ticket == request) homeLive?.let { feed ->
                    feed.state = feed.state.copy(recent = keys, hidden = hidden)
                    // Apply local dismissals before provider history can publish a card.
                    if (homeYouTube) actions.offer(Action(41, 0, ticket, viewerId = owner))
                    checkHomeReturns(feed)
                }
                if (active == 7 && ticket == request) {
                    recentKeys = keys
                    streamPage.recent(keys, hidden)
                    if (twitchConnected) recentChannels(ticket)
                }
            }
        }
    }

    private fun rememberStream(key: String? = null, forget: String? = null, remove: String? = null) {
        val profile = owner.toString()
        worker.execute {
            val store = getSharedPreferences("live_returns", MODE_PRIVATE)
            val previous = store.getString(profile, "").orEmpty().split(',')
            val keys = (listOfNotNull(key) + previous).filter {
                it.isNotEmpty() && it != remove && (forget == null || !it.startsWith(forget))
            }.distinct().take(50)
            // YouTube may still return the dismissed broadcast in its own watch history.
            val hidden = store.getStringSet("hidden:$profile", emptySet()).orEmpty().filterTo(mutableSetOf()) {
                it != key && (forget == null || !it.startsWith(forget))
            }
            if (remove?.startsWith("youtube:") == true) hidden.add(remove)
            store.edit().putString(profile, keys.joinToString(",")).putStringSet("hidden:$profile", hidden).apply()
            runOnUiThread {
                if (!isDestroyed && active == 0 && profile == owner.toString()) homeLive?.let { feed ->
                    feed.state = feed.state.copy(recent = keys, hidden = hidden)
                }
                if (!isDestroyed && active == 7 && profile == owner.toString()) {
                    recentKeys = keys
                    streamPage.recent(keys, hidden)
                    if (key != null && videoLayer == null) checkReturns()
                }
            }
        }
    }

    private var recentTicket = -1L
    private var recentRevision = 0L
    private fun recentChannels(ticket: Long) {
        if (recentTicket == ticket) return
        val channels = recentKeys.filter { it.startsWith("twitch:") }.joinToString(",") { it.substringAfter(':') }
        if (channels.isEmpty()) return
        recentTicket = ticket
        val revision = ++recentRevision
        twitchAccount.read("recent", channels) {
            if (active == 7 && ticket == request && revision == recentRevision) publishStreams("recent", it)
        }
    }

    private fun streamCategory(game: String) {
        val selection = ++gameRequest
        val ticket = request
        twitchAccount.read("category", game) {
            if (active == 7 && ticket == request && selection == gameRequest) publishStreams("category:$game", it)
        }
    }

    private fun streamSignIn() {
        startAccount()
        connectYouTube()
    }

    // screen: docs/screens/service-pairing.screen.md
    private fun twitchService(action: Int) {
        if (action == R.string.open_item) return enterStreams()
        if (action == R.string.disconnect) {
            val profile = owner
            twitchAccount.disconnect(profile) { success ->
                if (profile != owner || isDestroyed) return@disconnect
                if (success) {
                    twitchConnected = false
                    rememberStream(forget = "twitch:")
                } else notifyViewer(R.string.streams_denied)
                if (active == 7) refreshStreams() else if (active == 0) enterHome()
                settings.connections(viewer, preferences, selected = Service.TWITCH.ordinal)
            }
        } else startTwitchPairing(true)
    }

    private fun startTwitchPairing(fromSettings: Boolean) {
        val profile = owner
        fun finish(connected: Boolean) {
            if (isDestroyed || owner != profile) return
            if (!fromSettings) refreshStreams()
            else if (connected) enterStreams()
            else settings.connections(viewer, preferences, selected = Service.TWITCH.ordinal)
        }
        fun cancel() {
            twitchAccount.cancel()
            finish(false)
        }
        val prompt = AlertDialog.Builder(this).setTitle(R.string.streams_connect)
            .setMessage(if (twitchAccount.configured) R.string.loading else R.string.streams_client)
            .setNegativeButton(R.string.cancel) { sheet, _ -> sheet.cancel() }
            .setOnCancelListener { cancel() }.show()
        dialog = prompt
        if (!twitchAccount.configured) return
        fun connect() {
            twitchAccount.connect(profile, { code, link ->
                if (prompt.isShowing && profile == owner) {
                    prompt.dismiss()
                    val offer = PairingOffer(R.string.streams_twitch, code, "twitch.tv/activate", link)
                    dialog = ServicePairing(this, offer, libraryThread, ::cancel).also { it.show() }
                }
            }) { connected ->
                dialog?.dismiss()
                if (!connected) notifyViewer(R.string.streams_denied)
                finish(connected)
            }
        }
        if (!fromSettings) connect() else twitchAccount.restore(profile) { state ->
            if (!prompt.isShowing || owner != profile) return@restore
            if (state == TwitchStatus.DISCONNECTED) connect() else {
                prompt.dismiss()
                if (state != TwitchStatus.CONNECTED) notifyViewer(R.string.streams_denied)
                finish(state == TwitchStatus.CONNECTED)
            }
        }
    }

    private fun pairTwitch() {
        if (!twitchAccount.configured) {
            dialog = AlertDialog.Builder(this).setTitle(R.string.streams_twitch)
                .setMessage(R.string.streams_client).setNegativeButton(R.string.cancel, null).show()
            return
        }
        if (twitchConnected) {
            dialog = AlertDialog.Builder(this).setTitle(R.string.streams_forget)
                .setNegativeButton(R.string.cancel, null).setPositiveButton(R.string.disconnect) { _, _ ->
                    twitchAccount.disconnect(owner) { success ->
                        if (!success) notifyViewer(R.string.streams_denied)
                        else rememberStream(forget = "twitch:")
                        enterStreams()
                    }
                }.show()
            return
        }
        startTwitchPairing(false)
    }

    // screen: docs/screens/livestreams.screen.md#data
    private val returnCheck = object : Runnable {
        override fun run() {
            if (isDestroyed) return
            homeLive?.let {
                if (starts.resumed && videoLayer == null) checkHomeReturns(it)
                status.postDelayed(this, RETURN_INTERVAL_MS)
                return
            }
            if (active != 7) return
            if (starts.resumed && videoLayer == null && streamPage.checkingReturns) checkReturns()
            status.postDelayed(this, RETURN_INTERVAL_MS)
        }
    }

    private fun checkReturns() {
        if (twitchConnected) {
            recentTicket = -1L
            recentChannels(request)
        }
        if (signedIn && streamPage.checkingReturns) {
            for (kind in 41..42) actions.offer(Action(kind, 0, request, viewerId = owner, background = true))
        }
    }

    // screen: docs/screens/livestreams.screen.md#behaviours
    private fun twitchAudience(stream: JSONObject): String {
        val count = stream.optLong("viewers", -1).takeIf { it >= 0 }?.let {
            java.text.NumberFormat.getIntegerInstance(resources.configuration.locales[0]).format(it) +
                " " + message(R.string.streams_viewers)
        }
        return audienceLine(stream.getString("author"), count)
    }

    private val audienceCheck = object : Runnable {
        override fun run() {
            val layer = videoLayer ?: return
            val ticket = playbackGeneration
            if (reportingProvider == "twitch") {
                val item = streamRetry ?: return
                twitchAccount.read("recent", item.getString("channel")) { result ->
                    if (videoLayer !== layer || ticket != playbackGeneration) return@read
                    val row = result.optJSONArray("rows")?.optJSONObject(0)
                    if (row != null && row.optString("id") == item.getString("id")) {
                        layer.findViewById<TextView>(R.id.videoMeta).text = twitchAudience(row)
                    }
                    layer.postDelayed(this, AUDIENCE_INTERVAL_MS)
                }
            } else if (signedIn) youtubePlaying?.let {
                actions.offer(Action(44, -1, ticket, it, owner, background = true))
            }
        }
    }

    private fun watchStream(item: JSONObject) {
        playVideo(-1, queued = item)
    }

    private fun twitchUnavailable(item: JSONObject) {
        val prompt = AlertDialog.Builder(this).setTitle(item.getString("author"))
            .setMessage(R.string.play_failed)
            .setPositiveButton(R.string.chat) { _, _ ->
                discussion.openTwitch(item.getString("channel"), item.getString("broadcasterId"),
                    glass = glass, scale = scale, motion = motion, dismissed = streamPage::restore)
            }.setNegativeButton(R.string.cancel, null)
        prompt.setNeutralButton(R.string.retry) { _, _ -> watchStream(item) }
        dialog = prompt.show().anchorTo(Anchor.QUEUE, scale)
    }

    private var choosingForHome = false
    private var choosingForTv = false
    // screen: docs/screens/live-tv.screen.md#navigation
    private fun enterTv() {
        if (active != 6) {
            request++
            libraryBusy = false
            controlAt(selected)?.isSelected = false
            resetGrid()
            active = 6
        }
        focusTv(false)
        liveTv.open()
    }

    private fun focusTv(navbar: Boolean) {
        controlAt(selected)?.isSelected = false
        selected = activeTab
        controls[selected].isSelected = navbar
        if (navbar) controls[selected].requestFocusFromTouch()
    }

    private val liveTv by lazy { LiveTv(this, { scale }, { glass }, { motion }, ::focusTv) {
        if (active != 6) {
            request++
            libraryBusy = false
            controlAt(selected)?.isSelected = false
            resetGrid()
            active = 6
            focusTv(false)
        }
        starts.invalidate()
        if (surface?.autoplay == true) surface?.toggle()
        settings.close()
        clearChannelPages()
        dialog?.dismiss()
        closeVideo()
    } }

    private fun profilePicker(forYouTube: Boolean = false, forSearch: Boolean = false, forQueue: Boolean = false, forHome: Boolean = false, forTv: Boolean = false, forStreams: Boolean = false) {
        setupReturn = null
        choosingForHome = forHome
        choosingForTv = forTv
        choosingForStreams = forStreams
        choosingForQueue = forQueue
        choosingForSearch = forSearch
        choosingForYouTube = forYouTube
        request++
        libraryBusy = false
        focusLibrary()
        resetGrid()
        libraryRequest("profiles", term = message(R.string.viewer))
    }

    private var setupReturn: HomeAction? = null

    private var libraryService: Service? = null

    private fun returnFromLibrarySetup() {
        val service = libraryService
        libraryService = null
        if (service != null) {
            enterHome()
            settings.connections(viewer, preferences, selected = service.ordinal)
        } else if (setupReturn != null) enterHome() else libraryMenu()
    }

    private fun openLibrary(plex: Boolean, shortcut: String? = null, forget: Boolean = false, fromSettings: Boolean = false) {
        libraryService = if (!fromSettings) null else if (plex) Service.PLEX else Service.JELLYFIN
        setupReturn = if (fromSettings) null else controlAt(selected)?.tag as? HomeAction
        request++
        libraryBusy = false
        focusLibrary()
        resetGrid()
        provider = if (plex) "plex" else "jellyfin"
        if (forget) libraryRequest("forget") else if (shortcut == null) libraryRequest("restore") else libraryRequest("shortcut", term = shortcut)
    }

    // screen: docs/screens/tv-home.screen.md#library
    private var catalog: CatalogLocation? = null
    private var showReturn: Pair<Long, ShowCaller>? = null
    private var sectionsByName = emptyList<String>()
    private var previewCategory: Runnable? = null
    private var enterResults = false
    private var catalogLoading = false

    private fun libraryMenu() {
        if (catalog?.home == true && sidebar.available && !catalogLoading) {
            enterSidebar()
            return
        }
        sectionsByName = emptyList()
        browseCatalog(CatalogLocation(), preview = true)
    }

    private fun cancelCategoryPreview() {
        previewCategory?.let(status::removeCallbacks)
        previewCategory = null
    }

    private fun catalogSidebar() {
        val destination = catalog ?: return
        val names = listOf(message(R.string.yt_home)) + sectionsByName
        val index = sectionsByName.indexOf(destination.section) + 1
        val focused = sidebar.focused
        sidebar.show(names, index, scale, motion, preview = { row ->
            cancelCategoryPreview()
            // BP-NAV-015: the collection below the focused one.
            sectionsByName.getOrNull(row)?.let { warmLibrary("catalog", it) }
            val next = sectionsByName.getOrNull(row - 1).orEmpty()
            if (next != catalog?.section) {
                previewCategory = Runnable {
                    if (!isDestroyed && catalog != null && sidebar.focused) browseCatalog(CatalogLocation(next), preview = true)
                }.also { status.postDelayed(it, resources.getInteger(R.integer.collection_intent).toLong()) }
            }
        }, leave = ::cancelCategoryPreview) { row ->
            cancelCategoryPreview()
            val next = sectionsByName.getOrNull(row - 1).orEmpty()
            if (next == catalog?.section && catalogLoading) {
                enterResults = true
                resizeCollection(false)
                controls[activeTab].requestFocus()
                loading(if (catalog?.home == true) LoadingScene.Layout.HOME else LoadingScene.Layout.POSTERS)
                return@show
            }
            if (next != catalog?.section || catalog?.path?.isNotEmpty() == true || controls.size == tabs) {
                browseCatalog(CatalogLocation(next))
            } else {
                resizeCollection(false)
                enterResults = true
                focusCatalog()
            }
        }
        if (focused) sidebar.enter()
    }

    private fun focusCatalog() {
        if (!enterResults || catalogLoading) return
        enterResults = false
        if (controls.size > tabs) leaveSidebar(true)
        else if (catalog?.parent == null) enterSidebar()
    }

    // spec: docs/specs/tv-library.spec.md#unified-library
    private fun setWatched(ticket: Long, index: Int, watched: Boolean) {
        val destination = catalog ?: return
        if (request != ticket || libraryBusy || catalogLoading) return
        libraryBusy = true
        val data = JSONObject().put("index", index).put("watched", watched)
        searchRequest("setWatched", ticket, data) { result ->
            libraryBusy = false
            notifyViewer(if (result.optBoolean("complete")) R.string.watch_updated else R.string.watch_error)
            if (catalog === destination) browseCatalog(destination, refresh = true)
        }
    }

    private fun browseCatalog(destination: CatalogLocation, preview: Boolean = false, more: Boolean = false,
                              shuffle: Boolean = false, refresh: Boolean = false, loadedRows: Int = 0) {
        cancelCategoryPreview()
        val prior = page?.ticket
        val keep = catalog != null && sidebar.visible && destination.path.isEmpty() && sectionsByName.isNotEmpty()
        val search = SearchPage(++request, destination.section, accountEnabled = false)
        if (!more && !refresh) {
            controlAt(selected)?.isSelected = false
            resetGrid(keepSidebar = keep)
            catalog = destination
            active = if (destination.home) 0 else 2
            selected = activeTab
            provider = ""
            returning = false
            rendered = emptyList()
            if (!keep) catalogSidebar() else sidebar.mark(sectionsByName.indexOf(destination.section) + 1)
            if (preview) enterSidebar() else {
                sidebar.collapse()
                controls[selected].requestFocus()
            }
            findViewById<GridLayout>(R.id.grid).columnCount = columns
            findViewById<HomeBackdrop>(R.id.backdrop).reserve(sidebar.width)
            loading(if (destination.home) LoadingScene.Layout.HOME else LoadingScene.Layout.POSTERS)
            status.alpha = 0f
        }
        page = search
        libraryBusy = false
        catalogLoading = true
        enterResults = !preview
        if (!more && !refresh) status.text = ""
        val shuffleRequest = if (shuffle) starts.generation else null
        val data = JSONObject().put("path", destination.path).put("shuffle", shuffle)
        if (more) data.put("previous", prior).put("more", true)
        fun read(action: String) {
            if (isDestroyed || search.ticket != request || catalog == null) return
            searchRequest(action, search.ticket, data) { result ->
                search.library(result)
                if (search.pending) {
                    status.postDelayed({ read("pollSearch") }, POLL_MS)
                    return@searchRequest
                }
                catalogLoading = false
                if (refresh && result.optBoolean("more") && search.rows.size > loadedRows &&
                    selected - tabs >= search.rows.size) {
                    browseCatalog(destination, more = true, refresh = true, loadedRows = search.rows.size)
                    return@searchRequest
                }
                loaded()
                val names = result.optJSONArray("categories")
                if (names != null && sectionsByName.isEmpty() && names.length() > 0) {
                    sectionsByName = List(names.length()) { names.getString(it) }
                    val expanded = sidebar.visible
                    catalogSidebar()
                    if (!expanded) sidebar.collapse()
                }
                if (search.rows.isEmpty()) {
                    if (refresh) {
                        resetGrid(keepSidebar = true)
                        selected = activeTab
                        rendered = emptyList()
                    }
                    status.text = message(when (search.feedback()) {
                        R.string.find_failed -> R.string.library_error
                        R.string.find_offline -> R.string.home_connect
                        else -> R.string.library_empty
                    })
                    if (!more && search.feedback() != R.string.find_empty) showHomeActions(findViewById(R.id.grid), search.feedback())
                    if (more) reloadCollection() else focusCatalog()
                    return@searchRequest
                }
                publishCatalog(destination, search, more || refresh, result.optBoolean("more"), shuffleRequest)
            }
        }
        read("catalog")
    }

    // screen: docs/screens/tv-home.screen.md#library
    // Preserve the caller's selection while rebuilding a reconciled page in frame-sized groups.
    private fun publishCatalog(destination: CatalogLocation, search: SearchPage, more: Boolean,
                               hasNext: Boolean, shuffleRequest: Long?) {
        if (destination.home) configureShelves()
        val focus = if (destination.home && !more && destination.focus < 0)
            search.rows.indices.minByOrNull { ("library:" + search.rows[it].optString("shelf")).let { key -> shelves.order.rank(key, shelfFamily(key)) } } ?: 0
        else if (!more && destination.focus < 0) search.rows.indexOfFirst { it.optBoolean("nextEpisode") }.coerceAtLeast(0)
        else (if (more) selected - tabs else destination.focus).coerceIn(search.rows.indices)
        if (more) {
            resetGrid(keepSidebar = true)
            selected = activeTab
        }
        val grid = findViewById<GridLayout>(R.id.grid)
        parentStill = destination.still
        if (!destination.home) libraryArt = LibraryArt.collection(search.rows.map { it.optString("media") })
        grid.columnCount = columns
        if (libraryArt == LibraryArt.TRACK) findViewById<View>(R.id.album_sleeve).apply {
            clipToOutline = true
            visibility = View.VISIBLE
        }
        libraryHeading = destination.title
        status.text = destination.title
        rendered = search.rows.indices.map(search::choices)
        val ticket = search.ticket
        fun append(start: Int) {
            if (isDestroyed || ticket != request || catalog !== destination) return
            val frame = videoFrame(start, search.rows.size, columns)
            val buttons = frame.map { index ->
                val row = search.rows[index]
                val button = layoutInflater.inflate(R.layout.video, grid, false) as Button
                val detail = row.getString("detail").replace(" · ", getString(R.string.metadata_separator))
                val title = row.getString("title")
                button.maxLines = 2
                button.text = if (destination.home || detail.isBlank() || libraryArt == LibraryArt.TRACK) title else "$title\n$detail"
                button.setTag(R.id.detail_title, title)
                button.setTag(R.id.kicker, detail)
                button.setTag(R.id.detail_context_labels, detail)
                button.setTag(R.id.detail_summary, row)
                button.setTag(R.id.library_media, row.optString("media"))
                if (destination.home) {
                    val key = row.optString("shelf")
                    val label = when (key) {
                        "resume" -> R.string.resume
                        "recent" -> R.string.recent
                        else -> R.string.for_you
                    }
                    button.text = title
                    button.setTag(R.id.browse_shelf, Shelf("library:$key", message(label)))
                }
                button.setOnClickListener { send(-1, index + tabs) }
                addCard(grid, button, attach = !destination.home)
                button
            }
            controls = controls + buttons
            if (destination.home) shelves.append(grid, buttons, scale, motion, false, ::browseViewport)
            if (destination.home && (start == 0 || shelves.lead in frame)) feature()
            if (start == 0 && more) controls[activeTab].isSelected = false
            if (focus in frame) {
                if (enterResults) {
                    controls[selected].isSelected = false
                    selected = tabs + focus
                    focusCatalog()
                } else if (!destination.home && sidebar.focused) {
                    selected = tabs + focus
                    presentLibraryTitle()
                }
            }
            if (start <= columns * 2 || focus in frame || start - (selected - tabs) <= columns * 2) loadNearby()
            val next = frame.last + 1
            if (next < search.rows.size) {
                grid.postOnAnimation { append(next) }
            } else {
                if (hasNext && !destination.home) {
                    val button = layoutInflater.inflate(R.layout.video, grid, false) as Button
                    button.id = R.id.more
                    button.setText(R.string.yt_more)
                    button.setOnClickListener { send(-1, controls.lastIndex) }
                    addCard(grid, button)
                    controls = controls + button
                }
                if (shuffleRequest != null && starts.accepts(shuffleRequest) && !sidebar.focused && videoLayer == null && !libraryBusy && !queueBusy) shuffleCatalog()
            }
        }
        append(0)
    }

    private fun catalogRow(index: Int): JSONObject? {
        if (catalog != null) return page?.rows?.getOrNull(index)
        val choice = rendered.getOrNull(index)?.firstOrNull() ?: return null
        val search = page ?: return null
        return search.rows.getOrNull(search.rows.indices.firstOrNull { choice in search.choices(it) } ?: return null)
    }

    // screen: docs/screens/tv-show.screen.md
    private fun openFolder(row: JSONObject, show: Boolean = false, shuffle: Boolean = false) {
        val path = row.optString(if (show) "showPath" else "path")
        if (path.isBlank()) return
        val name = row.optString(if (show) "showTitle" else "title")
        val position = (selected - tabs).coerceAtLeast(0)
        val still = findViewById<HomeBackdrop>(R.id.backdrop).currentStill
        val overview = if (show && row.optBoolean("playable")) {
            catalog?.parent?.takeIf { it.title == name }?.summary.orEmpty()
        } else row.optString("summary")
        val child = catalog?.child(path, name, overview, position, show || row.optString("showPath").isNotEmpty(), still) ?: run {
            sectionsByName = emptyList()
            val caller = ShowCaller(if (active == 3) page?.text else null,
                row.getString("title"), row.optString("detail"), shelves.key(position))
            CatalogLocation(path = path, title = name, summary = overview, still = still, caller = caller)
        }
        browseCatalog(child, shuffle = shuffle)
    }

    private fun restoreCaller(caller: ShowCaller) {
        returning = false
        if (caller.query == null) enterHome()
        else {
            resetGrid()
            active = 3
            selected = activeTab
            controls[selected].requestFocus()
            rendered = emptyList()
            findMedia(caller.query)
        }
        showReturn = request to caller
    }

    // screen: docs/screens/tv-show.screen.md#behaviours
    private fun shuffleCatalog() {
        val search = page ?: return
        val playable = search.rows.indices.filter { search.rows[it].optBoolean("playable") && rendered[it].isNotEmpty() }
        val order = CatalogShuffle.start(search.ticket, playable)
        if (order == null) notifyViewer(R.string.library_empty) else openShuffled(order)
    }

    private fun openShuffled(order: CatalogShuffle) {
        if (order.ticket != request || page?.ticket != order.ticket || !starts.resumed) return
        val choice = rendered.getOrNull(order.row)?.firstOrNull() ?: return
        send(-4, tabs + order.row)
        openChoice(choice, shuffle = order)
    }

    private fun prompt(label: Int, submit: Int, accept: (String) -> Unit) {
        val field = EditText(this).apply {
            setSingleLine()
            hint = message(label)
            if (label == R.string.find_hint) filters = arrayOf(android.text.InputFilter.LengthFilter(256))
            imeOptions = EditorInfo.IME_ACTION_DONE or EditorInfo.IME_FLAG_NO_PERSONALIZED_LEARNING
        }
        val surface = AlertDialog.Builder(this).setView(field)
            .setNegativeButton(R.string.cancel) { sheet, _ -> sheet.cancel() }
            .setOnCancelListener { if (label == R.string.address) returnFromLibrarySetup() }
            .setPositiveButton(submit, null).show()
        dialog = surface
        val confirm = {
            val text = field.text.toString().trim()
            if (text.isNotEmpty()) {
                surface.dismiss()
                accept(text)
            }
        }
        surface.getButton(AlertDialog.BUTTON_POSITIVE).setOnClickListener { confirm() }
        field.setOnEditorActionListener { _, action, _ ->
            if (action == EditorInfo.IME_ACTION_DONE) { confirm(); true } else false
        }
        field.requestFocus()
    }

    // spec: docs/specs/tv-library.spec.md#sessions
    private fun pairingCurrent(ticket: Long) = ticket == request

    private fun libraryRequest(action: String, index: Int = 0, term: String = "", profile: Long = owner) {
        if (libraryBusy || active != 2 || catalog != null) return
        val playbackRequest = starts.generation
        val ticket = ++request
        libraryBusy = true
        status.text = message(R.string.library_busy)
        if (controls.size == tabs && action !in listOf("profiles", "select", "create", "poll", "cancel")) {
            loading(LoadingScene.Layout.GRID)
        }
        val payload = JSONObject().put("action", action).put("owner", profile).put("provider", provider)
            .put("pairingTicket", ticket)
            .put("index", index).put("term", term).toString()
        libraryThread.execute {
            if (request != ticket) return@execute
            val prefs = getSharedPreferences("installation", MODE_PRIVATE)
            val device = prefs.getString("device", null) ?: java.util.UUID.randomUUID().toString().also {
                if (!prefs.edit().putString("device", it).commit()) {
                    runOnUiThread {
                        if (ticket == request) { libraryBusy = false; loaded(); status.text = message(R.string.storage_error) }
                    }
                    return@execute
                }
            }
            val session = java.util.UUID.randomUUID().toString()
            val wire = JSONObject(payload).put("session", session).toString()
            val reply = JSONObject(library(filesDir.absolutePath, device, wire))
            if (reply.optString("kind") == "play") reply.put("session", session)
            runOnUiThread {
                if (ticket != request || active != 2 || isDestroyed) return@runOnUiThread
                libraryBusy = false
                loaded()
                val kind = reply.getString("kind")
                if (kind != "pending") {
                    pairing?.dismiss()
                    pairing = null
                }
                status.text = when {
                    kind == "play" -> libraryHeading ?: providerTitle()
                    provider.isEmpty() -> message(R.string.library)
                    else -> providerTitle()
                }
                if ((action == "forget" && kind == "connect") || action == "cancel") {
                    returnFromLibrarySetup()
                    return@runOnUiThread
                }
                when (kind) {
                    "profiles" -> {
                        val rows = reply.getJSONArray("rows")
                        if ((choosingForStreams || choosingForTv || choosingForHome || choosingForQueue || choosingForSearch || choosingForYouTube) && rows.length() == 1) {
                            libraryRequest("select", profile = rows.getJSONObject(0).getLong("id"))
                            return@runOnUiThread
                        }
                        val current = (0 until rows.length()).indexOfFirst { rows.getJSONObject(it).getLong("id") == owner }
                        profileIntent = null
                        dialog = profilePage(rows, current, scale, ::backdropMotion,
                            intent = { prefetchProfile(rows.getJSONObject(it).getLong("id")) }) { choice ->
                                if (choice == rows.length()) prompt(R.string.profile_name, R.string.save) {
                                    libraryRequest("create", term = it)
                                } else libraryRequest("select", profile = rows.getJSONObject(choice).getLong("id"))
                        }
                    }
                    "selected" -> {
                        if (owner != reply.getLong("id")) settings.discovered.clear()
                        owner = reply.getLong("id")
                        liveTv.profile(owner)
                        viewer = reply.getString("name")
                        provider = ""
                        clearProfilePresentation()
                        applyPreferences(reply.getJSONObject("preferences"))
                        if (choosingForStreams) enterStreams() else if (choosingForTv) enterTv() else if (choosingForQueue) {
                            controls[selected].isSelected = false
                            selected = 1
                            controls[selected].isSelected = true
                            controls[selected].requestFocus()
                            showQueue()
                        } else if (choosingForHome) enterHome() else if (choosingForSearch) enterSearch() else if (choosingForYouTube) openFeed() else libraryMenu()
                        choosingForHome = false
                        choosingForTv = false
                        choosingForStreams = false
                        choosingForQueue = false
                        choosingForSearch = false
                        choosingForYouTube = false
                    }
                    "connect", "expired" -> {
                        focusLibrary()
                        resetGrid()
                        fun connect() {
                            if (provider == "plex") libraryRequest("pair")
                            else prompt(R.string.address, R.string.connect) { libraryRequest("pair", term = it) }
                        }
                        if (action == "restore" && kind == "connect" && libraryService != null) {
                            connect()
                            return@runOnUiThread
                        }
                        val title = if (provider == "plex") R.string.plex else R.string.jellyfin
                        val builder = AlertDialog.Builder(this).setTitle(title)
                        if (kind == "expired") builder.setMessage(R.string.library_expired)
                        dialog = builder.setNegativeButton(R.string.cancel) { sheet, _ -> sheet.cancel() }
                            .setOnCancelListener { returnFromLibrarySetup() }
                            .setPositiveButton(R.string.connect) { _, _ -> connect() }.show()
                    }
                    "code", "pending" -> {
                        if (kind == "code") {
                            val offer = PairingOffer.library(provider == "plex", reply.getString("code"), term)
                            val sheet = ServicePairing(this, offer, libraryThread) {
                                request++
                                libraryBusy = false
                                libraryRequest("cancel")
                            }
                            pairing = sheet
                            dialog = sheet
                            sheet.show()
                        }
                        status.postDelayed({
                            if (request == ticket && pairing?.isShowing == true) libraryRequest("poll")
                        }, 2500)
                    }
                    "servers" -> {
                        val names = reply.getJSONArray("servers")
                        if (names.length() == 0) status.text = message(R.string.library_empty)
                        else dialog = AlertDialog.Builder(this).setTitle(R.string.server)
                            .setOnCancelListener { returnFromLibrarySetup() }
                            .choices(Array(names.length()) { names.getString(it) }) { _, choice -> libraryRequest("server", choice) }.show()
                    }
                    "page" -> {
                        libraryService = null
                        setupReturn = null
                        val previous = if (action == "more") selected - tabs else -1
                        val backdrop = when (action) {
                            "open" -> findViewById<HomeBackdrop>(R.id.backdrop).currentStill ?: parentStill
                            "more" -> parentStill
                            else -> null
                        }
                        if (previous >= 0) reply.put("focus", previous)
                        bindLibrary(reply, backdrop)
                    }
                    "exit" -> { emptyLibrary = false; focusLibrary(); libraryMenu() }
                    "play" -> if (starts.accepts(playbackRequest) && selected == index + tabs) playVideo(index, reply)
                    else -> {
                        val storage = kind == "storage"
                        val retry = if (storage && action in listOf("poll", "server")) "save" else action
                        status.text = message(when {
                            storage -> R.string.storage_error
                            action == "shortcut" -> R.string.shortcut_unavailable
                            else -> R.string.library_error
                        })
                        dialog = AlertDialog.Builder(this).setMessage(status.text)
                            .setNegativeButton(R.string.cancel) { sheet, _ -> sheet.cancel() }
                            .setOnCancelListener { if (libraryService != null || setupReturn != null) returnFromLibrarySetup() }
                            .setPositiveButton(R.string.retry) { _, _ -> libraryRequest(retry, index, term, profile) }.show()
                    }
                }
            }
        }
    }

    private fun clearProfilePresentation() {
        recordingBuffers.clear()
        clearChannelPages()
        channelPrompts.pending = null
        channelPicker = null
        HeadStart.clear()
        preparedRecording = null
        tabIntent = null
        historyPending = null
        signedIn = false
        if (started) actions.offer(Action(-2, 0, 0))
        cancelQueue()
        page = null
        rendered = emptyList()
        term = ""
        section = 0
        resetGrid()
        focusLibrary()
        status.text = viewer
    }

    private fun providerTitle() = message(if (provider == "plex") R.string.plex else R.string.jellyfin)

    // spec: docs/specs/tv-library.spec.md#browse
    private fun bindLibrary(reply: JSONObject, fallback: android.graphics.Bitmap? = null) {
        focusLibrary()
        resetGrid()
        parentStill = fallback
        sidebar.collapse()
        libraryHeading = reply.optString("heading").replace(" · ", getString(R.string.metadata_separator)).takeIf { it.isNotBlank() }
        status.text = libraryHeading ?: providerTitle()
        val grid = findViewById<GridLayout>(R.id.grid)
        val rows = reply.getJSONArray("rows")
        libraryArt = LibraryArt.collection(List(rows.length()) { rows.getJSONObject(it).optString("media") })
        grid.columnCount = columns
        val tracks = libraryArt == LibraryArt.TRACK
        if (tracks) {
            findViewById<android.widget.ImageView>(R.id.album_sleeve).apply {
                clipToOutline = true
                visibility = View.VISIBLE
            }
        }
        val shortcuts = reply.optJSONArray("shortcuts")
        moreAvailable = reply.getBoolean("more")
        val size = rows.length()
        val buttons = List(size) { index ->
            val button = layoutInflater.inflate(R.layout.video, grid, false) as Button
            button.maxLines = 2
            run {
                val row = rows.getJSONObject(index)
                button.setTag(R.id.library_media, row.optString("media"))
                if (shortcuts != null && !shortcuts.isNull(index)) {
                    button.setTag(R.id.library_shortcut, shortcuts.getString(index))
                }
                if (!row.isNull("section")) {
                    val symbol = when (row.getString("section")) {
                        "movie" -> R.drawable.player_play
                        "show" -> R.drawable.player_tv
                        "music" -> R.drawable.player_music_note
                        else -> R.drawable.player_server
                    }
                    button.setTag(R.id.library_section, symbol)
                    button.setPadding(button.paddingLeft, (18 * resources.displayMetrics.density * scale).toInt(), button.paddingRight, button.paddingBottom)
                    button.gravity = android.view.Gravity.CENTER
                    button.textSize = 17f
                    button.maxLines = 2
                    val icon = getDrawable(symbol)?.mutate()
                    icon?.setTintList(getColorStateList(R.color.label))
                    button.setCompoundDrawablesWithIntrinsicBounds(null, icon, null, null)
                }
                button.setTag(R.id.detail_summary, JSONObject().put("playable", row.getBoolean("playable")))
                val title = row.getString("title")
                val detail = row.getString("detail").replace(" · ", getString(R.string.metadata_separator))
                button.setTag(R.id.detail_title, title)
                button.setTag(R.id.kicker, detail)
                button.text = if (tracks || detail.isBlank()) title else android.text.SpannableStringBuilder(title).apply {
                    append("\n")
                    val start = length
                    append(detail)
                    setSpan(android.text.style.RelativeSizeSpan(0.86f), start, length, 0)
                    setSpan(android.text.style.ForegroundColorSpan(getColor(R.color.credit)), start, length, 0)
                }
            }
            button.setOnClickListener { send(-1, index + tabs) }
            addCard(grid, button)
            button
        }
        controls = controls + buttons
        if (buttons.isEmpty()) {
            controls[activeTab].requestFocus()
            emptyLibrary = true
            val empty = message(R.string.library_empty)
            status.text = libraryHeading?.let { getString(R.string.setting_summary, it, empty) } ?: empty
            return
        }
        controls[selected].isSelected = false
        selected = tabs + reply.getInt("focus").coerceIn(0, buttons.lastIndex)
        controls[selected].isSelected = true
        controls[selected].requestFocus()
        loadNearby()
        presentLibraryTitle()
        controls[selected].post { if (active == 2) alignLibrary() }
    }


    private var libraryPreview: LibraryPreview? = null
    private var previewCard: Button? = null
    @Volatile private var previewRevision = 0L
    private enum class PreviewState { PENDING, READY }
    private var previewState = PreviewState.PENDING

    private fun describeLibraryTitle(card: Button) {
        val folder = catalog?.takeIf { it.path.isNotEmpty() }
        if (folder != null) {
            val series = folder.series
            val context = if (series != null) folder.title else (card.getTag(R.id.kicker) as? String).orEmpty().takeUnless { it == folder.title }.orEmpty()
            val summary = folder.summary.ifBlank { (card.getTag(R.id.detail_summary) as? JSONObject)?.optString("summary").orEmpty() }
            libraryPreview?.describe(series ?: folder.title, context, summary, scale, false)
            if (!libraryBusy) status.text = card.getTag(R.id.detail_title) as? String ?: folder.title
            return
        }
        val fields = card.getTag(R.id.detail_summary) as? JSONObject
        libraryPreview?.describe(card.getTag(R.id.detail_title) as? String ?: card.text.toString(),
            card.getTag(R.id.kicker) as? String ?: "", fields?.optString("summary").orEmpty(),
            scale, columns == 4)
    }

    // screen: docs/screens/tv-home.screen.md#library
    private fun presentLibraryTitle() {
        if (libraryArt != LibraryArt.POSTER && catalog?.path.isNullOrEmpty()) return
        val card = controlAt(selected) ?: return
        if (card === previewCard || card.id == R.id.more) return
        val preview = libraryPreview ?: LibraryPreview(findViewById<android.view.ViewStub>(R.id.library_preview).inflate(),
            findViewById(R.id.backdrop), findViewById(R.id.navigation)).also { libraryPreview = it }
        previewCard = card
        previewState = PreviewState.PENDING
        describeLibraryTitle(card)
        val revision = ++previewRevision
        val fallback = parentStill
        if (fallback == null) preview.pending((card.compoundDrawables[1] as? TileArt)?.diffusion)
        else preview.picture(fallback, null, false)
        val index = selected - tabs
        val sampleGlass = glass
        val displayWidth = resources.displayMetrics.widthPixels
        fun current() = revision == previewRevision
        card.postDelayed({
            if (!current() || isDestroyed || active != 2) return@postDelayed
            val source = if (catalog != null) rendered.getOrNull(index)?.firstOrNull() ?: return@postDelayed else SearchChoice(provider, index)
            val payload = JSONObject().put("action", "artwork").put("owner", owner).put("provider", source.provider)
                .put("query", if (catalog != null) page?.ticket else null)
                .put("term", "").put("index", source.index).toString()
            libraryThread.execute {
                if (!current()) return@execute
                val plan = JSONObject(library(filesDir.absolutePath, "", payload))
                val secondary = plan.opt("fallback") as? String ?: return@execute
                plan.put("cover", secondary).remove("fallback")
                runOnUiThread submit@{
                    if (!current() || isDestroyed) return@submit
                    artwork.execute decode@{
                        if (!current()) return@decode
                        val image = loadCardImage(plan, displayWidth, current = ::current) ?: return@decode
                        if (!current() || image.width < image.height * 1.45f) return@decode
                        val sample = if (sampleGlass) diffuse(image) else null
                        runOnUiThread {
                            if (current() && !isDestroyed) {
                                previewState = PreviewState.READY
                                preview.picture(image, sample, motion)
                            }
                        }
                    }
                }
            }
        }, 160)
    }
}


private const val AUDIENCE_INTERVAL_MS = 30_000L
// A finished library read waits at most this long for its poll. The call never touches the network.
private const val POLL_MS = 80L
private const val RETURN_INTERVAL_MS = 60_000L
