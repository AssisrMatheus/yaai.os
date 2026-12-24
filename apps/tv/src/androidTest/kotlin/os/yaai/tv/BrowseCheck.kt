package os.yaai.tv

import android.app.Instrumentation
import android.content.Intent
import android.provider.Settings
import android.view.KeyEvent
import android.view.LayoutInflater
import android.view.View
import android.widget.Button
import android.widget.GridLayout
import android.widget.HorizontalScrollView
import android.widget.LinearLayout
import android.widget.ScrollView
import android.widget.TextView
import org.json.JSONArray
import org.json.JSONObject

// screen: docs/screens/tv-home.screen.md#for-you
/** Drive real Android strips with out-of-order page arrivals and no signed-in account. */
internal fun Instrumentation.checkBrowse() {
    runOnMainSync {
        val context = targetContext
        // spec: docs/specs/android-video.spec.md#lifetime-and-playback
        val buffers = RecordingBuffers()
        val firstPool = buffers.take()
        firstPool.setTargetBufferSize(8 * 1024 * 1024)
        val samples = List(64) { firstPool.allocate() }
        samples.forEach { firstPool.release(it) }
        buffers.recycle(firstPool)
        val reused = buffers.take()
        check(reused === firstPool && reused.unusedBytesAllocated == 2 * 1024 * 1024)
        val block = reused.allocate()
        check(samples.any { it === block })
        buffers.recycle(reused)
        check(buffers.take() !== reused)
        reused.release(block)
        buffers.recycle(reused)
        buffers.clear()
        check(buffers.take() !== reused)
        // screen: docs/screens/tv-home.screen.md#lifecycle
        val homeIntent = Intent(Intent.ACTION_MAIN).addCategory(Intent.CATEGORY_HOME).setPackage(context.packageName)
        val earlyHome = context.packageManager.queryIntentActivities(homeIntent,
            android.content.pm.PackageManager.MATCH_DIRECT_BOOT_AWARE).single().activityInfo
        check(earlyHome.name == HomeActivity::class.java.name && earlyHome.directBootAware)
        // screen: docs/screens/tv-settings.screen.md#device-controls
        val timers = mutableListOf<Intent>()
        for (seconds in listOf(3600, 36000, -1)) {
            check(requestProjectorTimer(seconds, { true }) { timers.add(it); it.component })
        }
        check(timers.map { it.getIntExtra("timeOffTime", 0) } == listOf(3600, 36000, -1))
        check(timers.map { it.getBooleanExtra("timeOffStatus", false) } == listOf(true, true, false))
        check(timers.all { it.component?.flattenToShortString() == "com.htc.closedialog/.TimeOffService" })
        check(!requestProjectorTimer(3600, { false }) { error("Unavailable service") })
        check(!requestProjectorTimer(3600, { true }) { null })
        check(!requestProjectorTimer(-1, { true }) { throw SecurityException() })
        check(!requestProjectorTimer(3600, { true }) { throw IllegalStateException() })
        // screen: docs/screens/tv-settings.screen.md#behaviours
        val services = JSONObject().put("source", "none")
        check(Service.TV.actions(services) == listOf(R.string.source_add))
        for (kind in listOf("xtream", "m3u")) {
            check(Service.TV.actions(services.put("source", kind)) == listOf(R.string.source_guide,
                R.string.source_edit, R.string.source_replace, R.string.source_delete))
        }
        for (service in Service.entries.filterNot { it == Service.TV }) {
            check(service.actions(services.put(service.key, false)) == listOf(R.string.connect))
            val connected = if (service == Service.YOUTUBE)
                listOf(R.string.open_item, R.string.yt_switch_channel, R.string.disconnect)
            else listOf(R.string.open_item, R.string.disconnect)
            check(service.actions(services.put(service.key, true)) == connected)
        }
        // screen: docs/screens/tv-home.screen.md#getting-started-and-recovery
        val firstRun = SearchPage(1, "", libraryEnabled = false)
        firstRun.account(JSONObject().put("error", true).put("unpaired", true))
        check(firstRun.feedback() == R.string.find_offline && firstRun.failedServices().isEmpty())
        firstRun.account(JSONObject().put("error", true))
        check(firstRun.feedback() == R.string.find_failed && firstRun.failedServices() == listOf(R.string.youtube))
        // screen: docs/screens/tv-settings.screen.md#projector-and-inputs
        check(firmwareTools { false }.isEmpty())
        val attempts = mutableListOf<Intent>()
        val general = Intent(Settings.ACTION_SETTINGS)
        check(openDestination(general, { true }) {
            attempts.add(it)
            if (it.component == null) throw android.content.ActivityNotFoundException()
        })
        check(attempts.size == 2 && attempts.first() === general)
        check(attempts.last().component?.flattenToShortString() == "com.android.tv.settings/.MainSettings")
        attempts.clear()
        check(openDestination(general, { true }, direct = true) { attempts.add(it) })
        check(attempts.single().action == null)
        check(attempts.single().component?.flattenToShortString() == "com.android.tv.settings/.MainSettings")
        check(openDestination(general, { false }, direct = true) { check(it === general) })
        check(openDestination(general, { error("Already opened") }) {})
        check(!openDestination(general, { false }) { throw SecurityException() })
        check(!openDestination(Intent(Settings.ACTION_WIFI_SETTINGS), { error("Wrong panel") }) { throw SecurityException() })
        check(openDestination(general, { true }) {
            if (it.component?.packageName != "com.android.settings") throw SecurityException()
        })
        val tools = firmwareTools { it.packageName in setOf("com.hysd.vafocus", "com.softwinner.awsource") }
        check(tools.single().label == R.string.input_source)
        check(firmwareTools { it.packageName == "com.softwinner.awsource" }.single().isInput)
        check(firmwareTools { it.packageName == "com.softwinner.awlivetv" }.single().isInput)
        val port = ProjectionTool(R.string.hdmi_input, Intent(Intent.ACTION_VIEW), input = "HDMI1")
        check((listOf(port) + firmwareTools { false }).all { it.isInput })
        val magcubic = firmwareTools {
            it.flattenToShortString() == "com.htc.magcubicos/.activity.settings.MainSettingActivity"
        }
        check(magcubic.single().label == R.string.projection && !magcubic.single().isInput)
        check(firmwareTools { it.className.endsWith(".TchjzActivity") }.isEmpty())
        check(firmwareTools { it.packageName == "com.hysd.vafocus" }.isEmpty())
        val projectorBuild = "Projector_20261201.110743"
        check(supportsOneTouch(magcubic, projectorBuild) { "1" })
        check(!supportsOneTouch(magcubic, projectorBuild) { null })
        check(!supportsOneTouch(magcubic, "other") { error("Unknown firmware") })
        check(!supportsOneTouch(tools, projectorBuild) { error("Input only") })
        var requests = 0
        check(requestOneTouch("0", "0") { requests++; true })
        check(requests == 1)
        check(!requestOneTouch("1", "0") { error("Already pending") })
        check(!requestOneTouch("0", "1") { error("Already running") })
        check(!requestOneTouch(null, "0") { error("Unknown state") })
        check(!requestOneTouch("0", "0") { false })
        val lumina = firmwareTools { it.packageName == "com.htc.luminaos" }
        check(lumina.any { it.label == R.string.projection } && lumina.none { it.label == R.string.auto_keystone })
        // screen: docs/screens/youtube-playback-controls.screen.md#android-tv
        val themed = android.view.ContextThemeWrapper(context, R.style.vision)
        val layer = LayoutInflater.from(themed).inflate(R.layout.playback, null)
        val presses = mutableListOf<Int>()
        val stripControls = PlayerStrip(layer, { presses.add(it) }, {}, 1.1f)
        stripControls.show(listOf(R.string.pause))
        val transport = listOf(R.string.queue_previous, R.string.pause, R.string.queue_next)
        stripControls.show(transport)
        stripControls.choose()
        check(stripControls.move(-1))
        stripControls.choose()
        check(!stripControls.move(-1))
        check(stripControls.move(1) && stripControls.move(1))
        stripControls.choose()
        check(presses == listOf(R.string.pause, R.string.queue_previous, R.string.queue_next))
        val buttons = layer.findViewById<LinearLayout>(R.id.playerActions)
        check(transport.indices.all { buttons.getChildAt(it).contentDescription == context.getString(transport[it]) })
        stripControls.hide()
        val home = LayoutInflater.from(context).inflate(R.layout.home, null)
        val viewer = home.findViewById<TextView>(R.id.viewer_name)
        val time = home.findViewById<TextView>(R.id.local_time)
        viewer.text = "Home"
        home.measure(View.MeasureSpec.makeMeasureSpec(1920, View.MeasureSpec.EXACTLY),
            View.MeasureSpec.makeMeasureSpec(1080, View.MeasureSpec.EXACTLY))
        home.layout(0, 0, 1920, 1080)
        check(time.left >= viewer.right && time.top + time.baseline == viewer.top + viewer.baseline)
        val root = LinearLayout(context).apply {
            id = R.id.home_content
            layoutParams = LinearLayout.LayoutParams(800, 400)
        }
        root.addView(View(context).apply { id = R.id.collection_pane; visibility = View.GONE })
        root.addView(View(context).apply { id = R.id.catalog_pane; visibility = View.GONE })
        val grid = GridLayout(context).apply {
            columnCount = 4
            alignmentMode = GridLayout.ALIGN_BOUNDS
        }
        root.addView(ScrollView(context).apply { addView(grid, 800, 400) }, 800, 400)
        fun layout() {
            val width = View.MeasureSpec.makeMeasureSpec(800, View.MeasureSpec.EXACTLY)
            val height = View.MeasureSpec.makeMeasureSpec(400, View.MeasureSpec.EXACTLY)
            root.measure(width, height)
            root.layout(0, 0, 800, 400)
        }
        fun cards(row: Int, count: Int) = List(count) {
            Button(context).apply {
                layoutParams = GridLayout.LayoutParams().apply {
                    width = 200
                    height = 120
                    setMargins(0, 0, 0, 0)
                }
                setTag(R.id.browse_shelf, Shelf("yt:$row", "", horizontal = row != 3))
                isFocusableInTouchMode = true
            }
        }
        val shelves = BrowseShelves()
        val first = cards(0, 6) + cards(1, 7) + cards(2, 4)
        shelves.mount(grid, first, 1f, false, false) {}
        layout()
        // Only the four-card row lacks a fifth card to clip at the trailing edge.
        check(shelves.unfilled(0, 4) { true } == "yt:2" && shelves.unfilled(0, 4) { false } == null)
        check(shelves.unfilled(0, 3) { true } == null)
        var index = checkNotNull(shelves.move(0, KeyEvent.KEYCODE_DPAD_DOWN))
        repeat(9) { index = checkNotNull(shelves.move(index, KeyEvent.KEYCODE_DPAD_RIGHT)) }
        check(index == 12 && shelves.nearEnd(index, 4))
        val focus = first[index]
        check(focus.requestFocus())
        shelves.align(grid, index, false)
        val strip = focus.parent.parent as HorizontalScrollView
        val offset = strip.scrollX
        check(offset == 600) { "Expected the fourth visible slot to end at the focused tile, got $offset" }
        // spec: docs/specs/android-video.spec.md#device-dialogue-check
        val videos = first.toMutableList()
        fun neighbor(from: Int, forward: Boolean) = shelfNeighbor(from, videos.size, forward,
            shelves::key, { videos[it].tag as? String })
        fun steps(from: Int) = DirectSteps(previous = neighbor(from, false) != null, next = neighbor(from, true) != null)
        videos.forEachIndexed { i, card -> card.tag = "video-$i" }
        check(directCompletion(steps(index), false, true) == CompletionAction.WAIT)
        val appended = cards(2, 3) + cards(1, 4)
        appended.forEachIndexed { i, card -> card.tag = "new-$i" }
        videos.addAll(appended)
        shelves.append(grid, appended, 1f, false, false) {}
        check(neighbor(index, true) == 20 && neighbor(20, false) == index)
        check(directCompletion(steps(index), false, false) == CompletionAction.NEXT)
        check(directCompletion(steps(videos.lastIndex), false, false) == CompletionAction.CLOSE)
        val queued = steps(videos.lastIndex).copy(entry = 7L)
        check(!queued.available(false) && directCompletion(queued, false, true) == CompletionAction.NEXT)
        layout()
        check(focus.hasFocus() && focus.parent.parent === strip && strip.scrollX == offset)
        check(!shelves.nearEnd(index, 4))
        check(shelves.unfilled(index, 4) { true } == null)
        check(shelves.move(index, KeyEvent.KEYCODE_DPAD_RIGHT) == 20)
        check(shelves.move(20, KeyEvent.KEYCODE_DPAD_LEFT) == 12)
        check(shelves.move(12, KeyEvent.KEYCODE_DPAD_DOWN) == 13)
        shelves.append(grid, cards(3, 2) + cards(4, 1), 1f, false, false) {}
        shelves.append(grid, cards(3, 3), 1f, false, false) {}
        layout()
        check(shelves.move(25, KeyEvent.KEYCODE_DPAD_RIGHT) == 27)
        check(shelves.move(24, KeyEvent.KEYCODE_DPAD_DOWN) == 29)
        check(shelves.move(29, KeyEvent.KEYCODE_DPAD_DOWN) == 26)
        shelves.clear()
        check(!shelves.enabled && shelves.move(12, KeyEvent.KEYCODE_DPAD_RIGHT) == null)
        val feed = HomeLive(context.getString(R.string.streams_history))
        feed.state = feed.state.copy(recent = listOf("twitch:news", "youtube:a", "youtube:ended"),
            hidden = setOf("youtube:hidden"))
        feed.receive("history", JSONObject("""{"rows":[{"source":"youtube","id":"hidden"}]}"""))
        check(feed.cards(null).isEmpty())
        feed.receive("youtube", JSONObject("""{"rows":[{"source":"youtube","id":"a","title":"Now"},
            {"source":"youtube","id":"hidden","title":"Dismissed"}]}"""))
        feed.receive("recent", JSONObject("""{"rows":[{"source":"twitch","channel":"news","id":"7","title":"News"}]}"""))
        feed.stations = stationCards(JSONArray("""[
            {"name":"Local","stations":[{"id":"1","title":"One"},{"id":"2","title":"Two"}]},
            {"name":"Empty","stations":[]},
            {"name":"Sports","stations":[{"id":"1","title":"One"},{"id":"3","title":"Three"}]}]"""))
        val live = feed.cards(null)
        val combined = feed.cards(JSONArray("""[{"id":"b","title":" NEWS ","live":true,"channel":"Local"},
            {"id":"c","title":"News","live":false}]"""))
        check(combined.first().alternatives.single().getString("video") == "b")
        check(combined.first().record.getString("channel") == "news")
        check(live.map { it.key } == listOf("twitch:7", "youtube:a", "1", "2", "3"))
        check(live.map { it.identity }.distinct().size == live.size)
        val tiles = cards(0, live.size).onEachIndexed { index, tile ->
            tile.setTag(R.id.browse_shelf, live[index].shelf)
            tile.text = live[index].record.getString("title")
        }
        shelves.mount(grid, tiles, 1.1f, false, false) {}
        layout()
        check(grid.childCount == 3 && shelves.key(0) == "streams:history")
        check(shelves.move(1, 20) == 2 && shelves.key(2) == "tv:Local")
        check(shelves.move(2, 22) == 3 && shelves.move(3, 20) == 4 && shelves.key(4) == "tv:Sports")
        check(shelves.move(4, 19) == 3 && shelves.move(3, 19) == 1)
        shelves.order = listOf(shelfId("tv:Sports"), "streams:history")
        shelves.mount(grid, tiles.take(4), 1.1f, false, false) {}
        shelves.append(grid, tiles.takeLast(1), 1.1f, false, false) {}
        layout()
        check(shelves.lead == 4 && shelves.move(-1, 20) == 4)
        check(shelves.move(4, 20) == 1 && shelves.move(1, 19) == 4)
        check(shelves.key(2) == "tv:Local" && shelves.move(1, 20) == 3)
        feed.receive("recent", JSONObject("""{"rows":[]}"""))
        check(feed.cards(null).first().key == "youtube:a")
        feed.receive("youtube", JSONObject())
        check(feed.cards(null).all { it.station })

        // screen: docs/screens/youtube-home.screen.md#tv-collections
        for (grouped in listOf(false, true)) {
            shelves.clear()
            grid.removeAllViews()
            val allocated = mutableSetOf<YouTubeCard>()
            val window = VideoWindow(grid, shelves, { index, entry, recycled ->
                val card = recycled ?: LayoutInflater.from(context).inflate(R.layout.youtube_card, grid, false) as YouTubeCard
                allocated.add(card)
                card.tag = entry.id
                card.text = "Card $index"
                card.layoutParams = GridLayout.LayoutParams().apply { width = 200; height = 120; setMargins(0, 0, 0, 0) }
                card.isFocusableInTouchMode = true
                card
            }, { it.tag = null })
            repeat(2400) { index ->
                val row = index / 60
                val shelf = if (grouped) Shelf("yt:$row", "Row $row") else null
                window.entries.add(VideoWindow.Entry(JSONObject().put("id", "$index"), shelf))
            }
            if (grouped) shelves.append(grid, emptyList(), 1f, false, false, {}, window.entries.map { checkNotNull(it.shelf) })
            for (anchor in listOf(0, 4, 10, 59, 60, 460, 1200, 1219, 2399, 100, 0)) {
                val range = if (grouped) shelves.nearby(anchor, 4) else nearbyRows(2400, anchor, 4).toList()
                window.display(range, anchor)
                layout()
                val card = window.mounted.getValue(anchor)
                check(card.tag == "$anchor" && card.requestFocus())
                if (grouped) {
                    shelves.align(grid, anchor, false)
                    val parent = card.parent.parent as HorizontalScrollView
                    check(card.left - parent.scrollX in 0..600) { "Card $anchor at ${card.left} with scroll ${parent.scrollX}" }
                    check(grid.childCount <= 7)
                } else {
                    check(card.top == anchor / 4 * 120) { "Card $anchor at ${card.top}" }
                    check(grid.childCount <= 22)
                }
                check(window.mounted.size <= 55)
                check(allocated.size <= if (grouped) 90 else 60) { "Allocated ${allocated.size} cards" }
            }
        }
    }
}
