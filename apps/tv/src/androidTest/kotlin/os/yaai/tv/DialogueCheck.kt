package os.yaai.tv

import android.app.Activity
import android.app.Dialog
import android.app.Instrumentation
import android.content.Intent
import android.graphics.Color
import android.os.Bundle
import android.os.SystemClock
import android.text.Spanned
import android.text.style.UnderlineSpan
import android.view.Gravity
import android.view.ViewGroup.LayoutParams.MATCH_PARENT
import androidx.media3.common.Format
import androidx.media3.common.MimeTypes
import androidx.media3.extractor.DefaultExtractorInput
import androidx.media3.extractor.Extractor
import androidx.media3.extractor.ExtractorOutput
import androidx.media3.extractor.PositionHolder
import androidx.media3.extractor.text.CueDecoder
import androidx.media3.extractor.text.CueEncoder
import androidx.media3.extractor.text.CuesWithTiming
import androidx.media3.extractor.text.SubtitleParser
import androidx.media3.ui.SubtitleView

// spec: docs/specs/android-video.spec.md#device-dialogue-check
@androidx.annotation.OptIn(androidx.media3.common.util.UnstableApi::class)
class DialogueCheck : Instrumentation() {
    private var saver = false
    private var queue = false
    private var prepareSleep = false
    private var scopes = false
    private var details = false
    private var browse = false
    private var streams = false
    private var twitch: String? = null
    private var simulate = false
    private var stall = false
    private var reject = false
    private var channelEmotes = false
    private var promotions: Bundle? = null

    override fun onCreate(arguments: Bundle?) {
        super.onCreate(arguments)
        saver = arguments?.getString("check") == "screensaver"
        queue = arguments?.getString("check") == "queue"
        prepareSleep = arguments?.getString("check") == "prepareSleep"
        promotions = arguments?.takeIf { it.getString("check") == "promotions" }
        scopes = arguments?.getString("check") == "scopes"
        details = arguments?.getString("check") == "details"
        browse = arguments?.getString("check") == "browse"
        streams = arguments?.getString("check") == "streams"
        twitch = arguments?.takeIf { it.getString("check") == "twitch" }?.getString("channel")
        simulate = arguments?.getString("simulate") == "true"
        stall = arguments?.getString("stall") == "true"
        reject = arguments?.getString("reject") == "true"
        channelEmotes = arguments?.getString("channelEmotes") == "true"
        start()
    }

    override fun onStart() {
        var stage = "load"
        try {
            // screen: docs/screens/tv-settings.screen.md#device-controls
            if (prepareSleep) {
                stage = "prepareSleep"
                val app = targetContext
                check(projectorTimerSeconds(android.os.Build.DISPLAY, 1) == null)
                check(SleepTimer.selected(app) == 0)
                val boot = android.provider.Settings.Global.getInt(app.contentResolver, android.provider.Settings.Global.BOOT_COUNT)
                val end = SystemClock.elapsedRealtime() + 20_000L
                check(app.getSharedPreferences("sleep-timer", 0).edit().clear()
                    .putInt("boot", boot).putInt("hours", 1).putLong("end", end).commit())
                finish(Activity.RESULT_OK, Bundle().apply { putLong("deadline", end) })
                return
            }
            promotions?.let {
                stage = "promotions"
                finish(Activity.RESULT_OK, checkPromotions(it))
                return
            }
            if (queue) {
                stage = "queue"
                checkQueue()
                finish(Activity.RESULT_OK, Bundle().apply { putString("queue", "passed") })
                return
            }
            if (saver) {
                stage = "screensaver"
                checkSaver()
                finish(Activity.RESULT_OK, Bundle().apply { putString("screensaver", "passed") })
                return
            }
            // spec: docs/specs/twitch.spec.md#playback
            twitch?.let {
                stage = "twitch"
                finish(Activity.RESULT_OK, checkTwitchLive(it, simulate, stall, reject))
                return
            }
            if (streams) {
                stage = "streams"
                val host = checkStreams()
                if (channelEmotes) {
                    stage = "channelEmotes"
                    checkChannelEmotes(host)
                }
                finish(Activity.RESULT_OK, Bundle().apply {
                    putString("streams", "passed")
                    if (channelEmotes) putString("channelEmotes", "passed")
                })
                return
            }
            if (browse) {
                stage = "browse"
                checkBrowse()
                finish(Activity.RESULT_OK, Bundle().apply { putString("browse", "passed") })
                return
            }
            if (scopes) {
                stage = "scopes"
                checkScopes()
                finish(Activity.RESULT_OK, Bundle().apply { putString("scopes", "passed") })
                return
            }
            if (details) {
                stage = "details"
                checkDetails()
                finish(Activity.RESULT_OK, Bundle().apply { putString("details", "passed") })
                return
            }
            System.loadLibrary("yaai_tv")
            stage = "attachments"
            checkAttachments()
            stage = "separate"
            checkSeparate()
            stage = "parse"
            val groups = parse()
            check(groups.size >= 4)
            stage = "window"
            val host = startActivitySync(Intent(targetContext, HomeActivity::class.java).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK))
            waitForIdleSync()
            lateinit var display: SubtitleView
            lateinit var dialog: Dialog
            runOnMainSync {
                display = SubtitleView(host).apply {
                    setBackgroundColor(Color.rgb(16, 24, 36))
                    setFractionalTextSize(0.072f)
                    setBottomPaddingFraction(0.32f)
                }
                dialog = Dialog(host, android.R.style.Theme_Material_NoActionBar_Fullscreen).apply {
                    setContentView(display)
                    show()
                    window?.setLayout(MATCH_PARENT, MATCH_PARENT)
                }
            }
            val clock = DialogueClock()
            var boundary = -1L
            val epoch = SystemClock.uptimeMillis()
            val positions = (0L until 5000L step 40L).toList() + listOf(1500L, 3000L, 4500L)
            positions.forEachIndexed { index, time ->
                stage = "clock $time"
                val group = groups.single { time * 1000 in it.startTimeUs until it.startTimeUs + it.durationUs }
                if (time % 40L != 0L || index >= 125) {
                    clock.clear()
                    boundary = -1
                }
                if (group.startTimeUs != boundary) {
                    boundary = group.startTimeUs
                    clock.receive(group.cues, boundary / 1000)
                }
                val frame = clock.frame(time)
                if (frame != null) {
                    val lines = frame.map { it.text.toString() }
                    check(lines.size == if (time in 1000L until 2000L) 2 else 1)
                    check(("Together" in lines) == (time in 1000L until 2000L))
                    val text = frame.single { it.text.toString() == WORDS }.text as Spanned
                    val mark = text.getSpans(0, text.length, UnderlineSpan::class.java).single()
                    val word = text.subSequence(text.getSpanStart(mark), text.getSpanEnd(mark)).toString().trim()
                    check(word == WORDS.split(' ')[((time % 4000) / 500).toInt()])
                    runOnMainSync { display.setCues(frame) }
                } else check(time % 500 >= 40)
                SystemClock.sleep((epoch + (index + 1) * 40L + (index - 124).coerceAtLeast(0) * 450L - SystemClock.uptimeMillis()).coerceAtLeast(0))
            }
            runOnMainSync { dialog.dismiss() }
            finish(Activity.RESULT_OK, Bundle().apply { putString("dialogue", "passed") })
        } catch (failure: Exception) {
            finish(Activity.RESULT_CANCELED, Bundle().apply {
                putString("dialogue", "$stage: ${failure.javaClass.simpleName} at ${failure.stackTrace.firstOrNull()?.lineNumber}")
            })
        }
    }

    // screen: docs/screens/tv-queue.screen.md#behaviours
    private fun checkQueue() {
        val host = startActivitySync(Intent(targetContext, HomeActivity::class.java).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK))
        waitForIdleSync()
        val events = mutableListOf<String>()
        val history = { _: String, _: String -> events.add("history"); Unit }
        fun holdOk() {
            waitForIdleSync()
            val key = android.view.KeyEvent.KEYCODE_DPAD_CENTER
            sendKeySync(android.view.KeyEvent(android.view.KeyEvent.ACTION_DOWN, key))
            SystemClock.sleep(android.view.ViewConfiguration.getLongPressTimeout() + 250L)
            sendKeySync(android.view.KeyEvent(android.view.KeyEvent.ACTION_UP, key))
            waitForIdleSync()
        }
        lateinit var drawer: QueueMenu
        lateinit var sheet: Dialog
        runOnMainSync {
            drawer = QueueMenu(host, { _, _ -> }, { 1f }, history) { verb, entry, _ -> events.add("$verb $entry") }
            val rows = org.json.JSONArray()
            for (entry in 1..2) rows.put(org.json.JSONObject().put("entry", entry).put("selected", entry == 2)
                .put("provider", "youtube").put("video", "recording").put("title", "Repeated").put("failed", false))
            drawer.show(rows, false)
        }
        holdOk()
        runOnMainSync {
            drawer.dismiss()
            check(events == listOf("remove 2"))
            val root = host.layoutInflater.inflate(R.layout.playback_shelf, null)
            sheet = Dialog(host).apply { setContentView(root); show(); window?.placePlaybackShelf() }
            val choices = PlaybackChoices(root, false, 1f, history, { _, _ -> },
                { events.add("remove ${it.entry}") }) { events.add("play") }
            choices.queue(listOf(PlaybackChoice("Repeated", "Plex", 3), PlaybackChoice("Repeated", "Plex", 4)), 0, false)
        }
        holdOk()
        runOnMainSync {
            sheet.dismiss()
            check(events == listOf("remove 2", "remove 3"))
        }
    }

    // spec: docs/specs/android-video.spec.md#matroska-attachments
    // screen: docs/screens/tv-screensaver.screen.md#input-and-accessibility
    private fun checkSaver() {
        val host = startActivitySync(Intent(targetContext, HomeActivity::class.java).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK))
        waitForIdleSync()
        runOnMainSync {
            val original = host.currentFocus
            // screen: docs/screens/tv-home.screen.md#featured-artwork
            val home = host.layoutInflater.inflate(R.layout.home, null)
            val backdrop = home.findViewById<OrbitBackdrop>(R.id.orbit_backdrop)
            val setup = ServiceSetup(home.findViewById(R.id.service_setup), backdrop)
            check(backdrop.visibility == android.view.View.GONE)
            setup.show(R.string.setup_home, R.string.setup_media, listOf(R.string.youtube), 1.1f)
            check(backdrop.visibility == android.view.View.VISIBLE)
            setup.hide()
            home.findViewById<HomeBackdrop>(R.id.backdrop).show(null, false, false)
            check(backdrop.visibility == android.view.View.GONE)
            var sample: IdleMedia? = null
            val primary = host.getColor(ViewerColor.SKY.color)
            val idle = Screensaver(host, { false }, { primary }) { sample }
            // screen: docs/screens/tv-screensaver.screen.md#lifecycle
            idle.focus(true)
            idle.preview()
            idle.focus(true)
            check(idle.visible)
            check(Screensaver(host, { false }) { null }.interrupted(home = true))
            idle.focus(false)
            check(!idle.visible)
            idle.focus(true)
            for (item in listOf(null, IdleMedia("Film", false, true), IdleMedia("Track", true, false))) {
                sample = item
                idle.preview()
                val orbit = host.findViewById<OrbitPhotos>(R.id.orbit)
                check((orbit.parent as android.view.View).keepScreenOn)
                check(orbit.primary == primary)
                val clock = host.findViewById<android.widget.TextClock>(R.id.saver_clock)
                val credit = host.findViewById<android.widget.TextView>(R.id.saver_credit)
                val data = org.json.JSONObject().put("photographer", " Ada ").put("secondary_creator", "NASA")
                check(nasaCredit(data) == "Ada · NASA")
                check(nasaCredit(data.put("photographer", "NASA")) == "NASA")
                check(nasaCredit(data.put("photographer", " ").put("secondary_creator", org.json.JSONObject.NULL)) == null)
                check(clock.alpha == .9f && !credit.isShown)
                check(credit.textSize == host.resources.getDimension(R.dimen.duration_size))
                val corners = listOf(Gravity.TOP or Gravity.RIGHT, Gravity.TOP or Gravity.LEFT,
                    Gravity.BOTTOM or Gravity.LEFT, Gravity.BOTTOM or Gravity.RIGHT, Gravity.TOP or Gravity.RIGHT)
                for ((index, corner) in corners.withIndex()) {
                    val name = if (index % 2 == 0) "Ada" else null
                    checkNotNull(orbit.onPresented)(name)
                    check((clock.layoutParams as android.widget.FrameLayout.LayoutParams).gravity == corner)
                    check(credit.isShown == (name != null))
                    check(credit.text.toString() == name.orEmpty())
                    val details = host.findViewById<android.widget.LinearLayout>(R.id.saver_details)
                    val side = if (index == 2) Gravity.RIGHT else Gravity.LEFT
                    check(details.alpha == .9f)
                    check(details.gravity and Gravity.HORIZONTAL_GRAVITY_MASK ==
                        if (index % 2 == 0) Gravity.RIGHT else Gravity.LEFT)
                    check(credit.gravity and Gravity.HORIZONTAL_GRAVITY_MASK == side)
                }
                val title = host.findViewById<android.widget.TextView>(R.id.saver_title)
                val state = host.findViewById<android.widget.TextView>(R.id.saver_state)
                check(title.isShown == (item != null))
                if (item != null) {
                    check(title.text.toString() == item.title)
                    check(title.compoundDrawablesRelative.first() != null)
                }
                check(state.isShown == (item?.paused == true))
                check(state.text == host.getString(R.string.saver_paused))
                val key = android.view.KeyEvent.KEYCODE_DPAD_CENTER
                check(idle.key(android.view.KeyEvent(android.view.KeyEvent.ACTION_DOWN, key)))
                check(idle.key(android.view.KeyEvent(android.view.KeyEvent.ACTION_UP, key)))
                check(host.findViewById<android.view.View>(R.id.orbit) == null)
                check(!idle.interrupted(home = true))
                check(host.currentFocus === original)
            }
            idle.focus(false)
            checkPickerColor(host)
        }
    }

    // screen: docs/screens/tv-home.screen.md#featured-artwork
    private fun checkPickerColor(host: Activity) {
        val profiles = org.json.JSONArray()
        for (color in listOf(ViewerColor.ROSE, ViewerColor.SKY)) {
            profiles.put(org.json.JSONObject().put("name", color.key).put("primary_color", color.key))
        }
        val page = host.profilePage(profiles, 0, 1.1f, { null }) { error("Hover selected a viewer") }
        val backdrop = page.findViewById<OrbitBackdrop>(R.id.profile_backdrop)
        val row = page.findViewById<android.view.ViewGroup>(R.id.profile_row)
        val rose = host.getColor(ViewerColor.ROSE.color)
        val sky = host.getColor(ViewerColor.SKY.color)
        check(backdrop.primary == rose)
        check(row.getChildAt(1).requestFocusFromTouch())
        check(backdrop.primary == sky)
        fun hover(action: Int) {
            val event = android.view.MotionEvent.obtain(0, 0, action, 20f, 20f, 0)
            event.source = android.view.InputDevice.SOURCE_MOUSE
            row.getChildAt(0).dispatchGenericMotionEvent(event)
            event.recycle()
        }
        hover(android.view.MotionEvent.ACTION_HOVER_ENTER)
        check(backdrop.primary == rose)
        hover(android.view.MotionEvent.ACTION_HOVER_EXIT)
        check(backdrop.primary == sky)
        page.dismiss()
    }

    private fun checkAttachments() {
        // EBML id 0x1941A469, three-byte vint length 1 MiB. Fail on *any* payload read.
        val header = byteArrayOf(0x19, 0x41, 0xa4.toByte(), 0x69, 0x30, 0, 0)
        val stride = 1048576L + header.size
        val extractor = LibraryExtractors().createExtractors().single { it.underlyingImplementation is androidx.media3.extractor.mkv.MatroskaExtractor }
        extractor.init(ExtractorOutput.PLACEHOLDER)
        try {
            val target = PositionHolder()
            repeat(3) { index ->
                var consumed = 0
                val input = DefaultExtractorInput({ data, offset, count ->
                    if (index == 2) -1 else {
                        check(consumed + count <= header.size)
                        header.copyInto(data, offset, consumed, consumed + count)
                        consumed += count
                        count
                    }
                }, stride * index, stride * 2)
                val result = extractor.read(input, target)
                if (index == 2) check(result == Extractor.RESULT_END_OF_INPUT)
                else check(result == Extractor.RESULT_SEEK && target.position == stride * (index + 1))
            }
        } finally {
            extractor.release()
        }
    }

    // spec: docs/specs/android-video.spec.md#device-dialogue-check
    private fun checkSeparate() {
        val source = "[Events]\nFormat: Start, End, Text\n" +
            "Dialogue: 0:00:01.00,0:00:02.00,🌕{\\c&H332211&\\i1}字 <b>{\\r}!"
        val bytes = AssReader(source.byteInputStream()).dialogue()
        val parser = StyledParsers().create(Format.Builder().setSampleMimeType(MimeTypes.TEXT_VTT).build())
        val track = parser.parseToLegacySubtitle(bytes, 0, bytes.size)
        val text = track.getCues(1_500_000).single().text as Spanned
        check(text.toString() == "🌕字 <b>!")
        val color = text.getSpans(2, 3, android.text.style.ForegroundColorSpan::class.java).single()
        check(color.foregroundColor == Color.rgb(17, 34, 51))
        check(text.getSpanStart(color) == 2 && text.getSpanEnd(color) == 7)
        check(text.getSpans(2, 3, android.text.style.StyleSpan::class.java).single().style == android.graphics.Typeface.ITALIC)
        check(track.getCues(2_000_000).isEmpty())
    }

    private fun parse(): List<CuesWithTiming> {
        val song = WORDS.split(' ').joinToString(" ") { "{\\k50}$it" }
        val sample = """
            [Script Info]
            PlayResX: 640
            PlayResY: 360
            [Events]
            Format: Start, End, Text
            Dialogue: 0:00:00.00,0:00:04.00,$song
            Dialogue: 0:00:01.00,0:00:02.00,{\an8\p1}m 0 0 l 1 1{\p0}Together
            Dialogue: 0:00:00.00,0:00:04.00,{\p1}m 0 1
            Dialogue: 0:00:00.00,0:00:04.00,{\p1}m 0 1
            Dialogue: 0:00:04.00,0:00:08.00,$song
        """.trimIndent().toByteArray()
        val groups = mutableListOf<CuesWithTiming>()
        val parser = StyledParsers().create(Format.Builder().setSampleMimeType(MimeTypes.TEXT_SSA).build())
        parser.parse(sample, 0, sample.size, SubtitleParser.OutputOptions.allCues()) { group ->
            val data = CueEncoder().encode(group.cues, group.durationUs)
            groups.add(CueDecoder().decode(group.startTimeUs, data, 0, data.size))
        }
        val standalone = StyledParsers().create(Format.Builder().setSampleMimeType(MimeTypes.TEXT_SSA).build())
        val cursor = CaptionCursor(standalone.parseToLegacySubtitle(sample, 0, sample.size))
        for (time in listOf(0L, 500L, 1500L, 1100L, 3750L, 4250L, 250L)) {
            val frame = checkNotNull(cursor.frame(time))
            check(frame.size == if (time in 1000L until 2000L) 2 else 1)
            val text = frame.single { it.text.toString() == WORDS }.text as Spanned
            val mark = text.getSpans(0, text.length, UnderlineSpan::class.java).single()
            val word = text.subSequence(text.getSpanStart(mark), text.getSpanEnd(mark)).toString().trim()
            check(word == WORDS.split(' ')[((time % 4000) / 500).toInt()])
            check(cursor.frame(time + 1) == null)
        }
        check(cursor.frame(8000L)?.isEmpty() == true)
        return groups
    }

    private companion object {
        const val WORDS = "One two three four five six seven eight"
    }
}
