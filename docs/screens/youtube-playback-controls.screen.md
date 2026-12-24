---
description: Control the current YouTube video from a strip over the picture.
tags: [screens, youtube]
---

# YouTube playback controls

## Name

YouTube playback controls, a subview of YouTube Home.

## Description

Reveal a simple strip along the lower edge of the playing video. The picture keeps its size when the strip appears.

## View

```text
|                         video                         |
| [Pause]  elapsed [========------------] duration      |
| [Volume down]  75%  [Volume up]                       |
```

## Data

The current player supplies elapsed time, buffered end, duration, pause state and volume. An unknown duration leaves the progress bar indeterminate and disables position selection.

## States

Hidden on entry. Pointer entry or movement reveals the strip. After three seconds without interaction it hides, including while paused. Seeking keeps it visible until release.

## Lifecycle

Each video starts with fresh controls. Leaving playback clears the timer and any pending seek gesture.

## Props

The parent supplies the active video session and its transport actions.

## Events

Pointer movement and control activation renew the timeout. Playback changes refresh the displayed values.

## Hooks and callbacks

A control sends its action to the current session. Updates from a previous video cannot affect this strip.

## Behaviours

- Activate Play or Pause to toggle playback. The button names the action available next.
- The progress bar shows the buffered span from the start up to the buffered end, behind the elapsed fill. It grows as the player buffers the whole video.
- Click the progress bar to seek to that position, or drag to preview a position and release to seek. The fill, handle and elapsed time follow pointer movement continuously, including directly over the track. On click or release, keep the chosen position visible while the player seeks.
- Open Quality with the strip button, Q or the remote Menu key. Show the resolutions exposed by the current video, with the active resolution checked. Arrows move the highlight, OK switches tracks in place, preferring the highest available frame rate at the new resolution, and Back dismisses the picker. Keep the strip visible while choosing. Disable Quality until video tracks are known.
- On Android TV, open Quality directly from the icon row when multiple resolutions are available. For recordings show the selected resolution, retain position, pauses, playback speed and active captions across changes, and return to the previous resolution if the replacement fails to start. Live broadcasts also offer automatic selection.
- Activate either volume button to adjust volume by five percentage points.
- Clicking elsewhere on the picture retains its pause or resume action. Each control handles its own click once.

## Navigation

Shown over playback in [[screens/youtube-library.screen]]. Back returns to the selected title.

## Input and accessibility

OK or Enter toggles playback, Left and Right seek five seconds, and Up and Down adjust volume. Transport input reveals the controls. Buttons expose action names and a pointing cursor. The seek bar exposes its current value and gives drag feedback through release.

### Android TV

Keep the underlying page out of the drawing pass during full-screen playback. Restore it only when leaving playback, including after a failed open. Choosing another video from More from this channel keeps the page covered through the switch.

For direct video, flank Play or Pause with available Previous and Next actions. During Shuffle, use the temporary order from [[screens/tv-show.screen#Behaviours]] until the viewer exits or chooses another title. A playable viewer queue takes precedence even during Shuffle, starting with its first available entry. Otherwise use only the originating YouTube row, numbered show order across seasons or the server movie collection. Skip unavailable queue entries. On normal completion follow Next once. Do not wrap, cross YouTube shelves or advance after stop or error. Ignore responses for replaced sessions.

Open Comments beside a recording as described by [[screens/youtube-home.screen#TV discussion]]. For signed-in broadcasts, Live chat in More opens a trailing panel beside the video. Place a circular icon button at the top left of the chat panel beside the heading. Use layers to offer overlay and a divided screen to offer side by side. After 700 ms of hover or remote focus show the next action as a tooltip for two seconds. Name it immediately for accessibility. Activation switches placement in one step without moving the reader. Left or Right from any message returns to placement. Comments stay modal. Live chat is not: it stays open while the transport reveals and hides as usual, layered above the video and below the transport strip, and the title wraps before an overlaid panel. Opening chat focuses placement. Left from placement, or Menu, moves focus to the transport; Right from the last transport icon returns to the reader. Input inside chat never reveals the transport, and the transport never takes focus from chat by revealing. Back first hides a visible transport, then closes chat and restores the picture with focus on the hidden transport, then stops playback. Read only the selected broadcast while the panel is open. Follow the latest messages, preserving the reader’s position while browsing older messages. Keep the last 100 messages. Resolve exact BetterTTV channel, shared and global names in that order. Use only the validated public broadcast channel ID for the YouTube channel catalogue. Fall back to global names if the owner is unavailable. Play animated originals inline with the same cache, reduced motion and lifecycle rules as [[specs/twitch-chat.spec#Emotes]]. Never send video IDs, credentials or chat content to BetterTTV. Keep the original text for unavailable emotes and accessible reading. Show disabled, waiting or failed states without disturbing playback.

Keep chat at its original panel width. Use compact 14 sp messages and stable contrasting author colors. Pin the latest message to the bottom and scroll up over 110 ms for one or two arrivals. Snap for bursts, reduced motion and initial history. Keep the reader anchored when reviewing older messages. After four idle seconds reclaim the heading area for chat until remote, pointer or touch input reaches chat. Never let a poll reveal the header.

Center BetterTTV emotes inline at up to 1.75 times the text size, preserving aspect ratio. Give YouTube's own emoji and member badges priority. Play native global and channel live emoji when the supplied artwork is animated. Use the shared motion settings, image limits and lifecycle. Keep static originals, badges and recording comments still. Reuse the downloaded bytes for a still fallback. Fetch their images over HTTPS from yt3.ggpht.com and yt3.googleusercontent.com. For live emoji also accept YouTube's versioned PNG files under www.youtube.com/s/gaming/emoji/. Never send credentials or follow redirects. Keep Unicode sequences or accessible labels visible while artwork loads or fails. Reuse decoded images while the panel is open and let failed downloads retry after a delay.

Anchor playback option lists above the trailing controls. Contain focus in the list, distinguish the saved choice from the focused row and restore the invoking control on dismissal.

For opted-in YouTube recordings, mark every valid SponsorBlock skip interval before and after it plays. Preserve the time scale during scrubbing. Clear markers on replacement, unknown duration, live playback or disabled lookups. The playhead remains visible above the bands.

On TV with SponsorBlock enabled, automatically skip only paid promotions and unpaid or self-promotions. Honor mute-only reports for those categories by silencing just the recording during the interval, including on replay. Leave other categories and full-video labels alone. After an automatic skip, show only a subdued top-right notice for four seconds, even if it overlaps the title, without a sound or advance warning. Automatic seeks must not reveal the playback controls or restart their timeout. Show the duration without skips in parentheses beside the original duration. Count overlaps once, exclude mutes and keep seeking on the original timeline. No submission or editing controls.

Show Live for a broadcast and the offset when behind the live edge. Label audio with the language, provider label and readable codec or channel name when known. Distinguish otherwise identical tracks by number. Show one Jump to live action immediately beside Play or Pause when behind. Hide recording speed, elapsed time and the fixed-duration seek bar on live timelines. Offer Auto and the available video qualities for adaptive playback. On recordings show elapsed time and duration together only once duration is known.

When a library video has multiple direct files, list them first in Quality with their technical differences and checked selection. Switch at the current position, retaining pause, speed and compatible tracks. Recover once to the prior version on startup failure. Show conversion controls for the default file only. From a default-file conversion, return to Original before choosing a different file. When an alternate needs compatible audio, indicate AAC on that selection and keep the other versions reachable.

In the shared player, Quality for a Plex or Jellyfin video offers the original, repackaging, compatible audio and a last-resort video conversion. Only Jellyfin targets a maximum of 1080p. These choices describe requests. Do not represent them as measured stream properties. Keep Back available during a switch.

On Android TV keep text inside the TV safe area and above the transport when visible. Use hardware volume keys for output. Start focus on Play, Pause or Retry. Flank it with available previous and next actions, followed by the clock. Keep available lyrics or credits, audio, subtitles and queue on the right. Group remaining actions in More, including source, speed, quality, subtitle adjustment, add to queue and channel actions. Adjust subtitles appears while text subtitles show and opens [[screens/tv-subtitle-controls.screen]]. Show the action names there. Back dismisses the list and restores More. Use monochrome Nucleo UI icons and a bright circular focus. Expose action names to accessibility services immediately. Restore remote focus after a pointer gesture or dialog dismissal without waiting for a second arrow press. For actions other than Play and Pause show a short label below the focused icon after a 700 ms dwell. Clear it after two seconds or on movement, dismissal or activation. Keep the top-left title visible while the timeline has focus. Include the channel, relative publication date and view count when supplied for a YouTube recording. For library video use readable title artwork with a text fallback and the release year when available. Hide this group with the controls. Timeline focus alone follows playback and expires after inactivity. An uncommitted seek stays visible.

Left and Right move across visible icons. Up focuses the timeline and Down returns to the icons. Menu reveals the controls. Down from the picture or icons opens playback choices directly. With controls hidden, Left or Right enters timeline navigation with a five-second step. On the timeline move in five-second steps. Show a frame above the thumb with the chosen time. Clamp it inside both screen edges. OK commits and Back cancels without changing position. Pointer drag shares this preview and seeks on release. While moving, sample the target every 85 ms and hold the last image between samples to avoid collapsing the preview. After movement settles, drop a missing replacement after 400 ms. Clear stale frames immediately on replacement, seek or exit. Show time alone if no real frame is available. Keep the timeline visible throughout preview. A live broadcast has no fixed seek preview. Dedicated Play and Pause set the requested intent even while buffering. Play/Pause toggles. Rewind and Fast Forward step through a recording by five seconds. Previous and Next follow the same available neighbours as the transport buttons. Retry after a failed direct step keeps the selected title. Stop closes playback. These dedicated commands never activate the focused icon. For a recording with alternate audio, show the selected track under Audio even when there is only one video quality. Keep that selection on quality changes. Offer speed for recordings, available audio tracks and supported text subtitles with an explicit Off. Identify the current choice, return to playback on selection and let Back close the chooser before leaving playback.

Use the Allo family from [[screens/tv-home.screen]] with tabular digits for elapsed and total time. Show the selected title and opening status immediately, then reveal transport on the first frame and each input. While playing, hide the transport after three seconds without input. Pause keeps the overlay visible until Back. For recordings and live broadcasts alike, once playback has started Back hides the visible transport and title without changing playback; the next input reveals them again. Back stops playback and restores focus only when no overlay is shown. Back still cancels startup and leaves a failure directly. Show a retry action for failure. The resolution worker receives only a validated public video ID. It must never receive account tokens, browser cookies or user configuration.

When opening playback reserve the title, timeline and control positions. After a brief wait show a compact activity indicator while opening or buffering. Keep the last frame if available, respect reduced motion with stationary feedback, announce the operation and clear it on recovery, failure or exit.

On video and [[screens/now-playing.screen]], refresh the visible timeline and clock independently of actions. Sample elapsed and buffered positions from the player, including buffering while paused. The neutral span ends at the last continuously playable instant across memory and verified local storage, including a mounted card. Keep the viewer colour for elapsed time and leave gaps unfilled. Leave the thumb to the viewer during a seek. Stop presentation updates when hidden or closed.

Limit the title to two lines. Keep a continuous rounded track. Below it, give Play, Pause or Retry the largest circle. Separate the quieter circular tools on the far side with flexible space. Keep targets at least 48 logical units across at every interface size. Show focus with a paper disc and dark symbol, and press with an immediate change of fill. Focus and clock changes never move neighbouring controls or animate, including in reduced motion.

At rest use a slim rail with distinct buffered and played spans and a small position mark. Leave a disabled rail without a mark for an unknown length. For live video show Live or the measured delay. Show the rolling rail only on seekable broadcasts. Use the same directional, pointer and media key controls as recordings. Preview time behind live without requesting a recording frame. Give a focused seek a thicker track and larger handle in the same space. Keep the elapsed and total clock stable during preview. Pair the proposed time with negative remaining time above the handle, even without a thumbnail. Expose this value on the adjustable control. Return focus to the originating action on commit or cancellation.

When a library item has no loaded collection or search siblings, look up other episodes of its season or tracks of its album on the playing server. Keep the queue interactive and the current program playing during the read. Leave unrelated titles out.

On TV open a bottom sheet in place of the strip. Show Queue first. Below it show More from this channel for YouTube, or Related titles for a library. Left and Right browse each row. Down moves to the second row and Up from the first available row restores the control. Give each row its own noninteractive artwork and text placeholders while waiting. Announce the pending row by name. Keep the first row usable while the second loads. Never move existing focus on a late reply. Keep the control position for dismissal. Label the next item once and omit repeated queue labels. Offer the active viewer’s [[screens/tv-queue.screen]] occurrences in order, starting focus on the next available item. Exclude the playing occurrence and failed entries. Include available playable siblings from the open library collection or explicit library search results. For signed-in YouTube request the current video’s channel uploads. Only match the current channel when using local videos. Never treat every search match as a channel sibling. Show the source or context, title and available artwork. Never fill gaps from a general feed. Hold OK on a queued item to remove it. Keep other queue actions on the Queue icon. Allow Back while loading and distinguish an empty selection from a failed read. Directions browse, OK or a click plays the chosen item, and Back restores the previous control without changing playback.

## Covers

- `apps/tv/src/main/kotlin/os/yaai/tv/SponsorBand.kt`
- `apps/tv/src/main/kotlin/os/yaai/tv/Community.kt`
- `apps/tv/src/main/kotlin/os/yaai/tv/VideoSurface.kt`
- `apps/tv/src/test/kotlin/os/yaai/tv/SponsorBandTest.kt`

- `apps/tv/src/androidTest/kotlin/os/yaai/tv/BrowseCheck.kt`

- `apps/tv/src/test/kotlin/os/yaai/tv/DiscussionTest.kt`

- `apps/tv/src/main/kotlin/os/yaai/tv/Discussion.kt`
- `apps/tv/src/main/kotlin/os/yaai/tv/ChatEmotes.kt`
- `apps/tv/src/test/kotlin/os/yaai/tv/ChatEmotesTest.kt`
- `apps/tv/src/main/res/layout/discussion.xml`

- `apps/tv/src/main/res/layout/playback_shelf.xml`

- `apps/tv/src/main/kotlin/os/yaai/tv/PlaybackTimeline.kt`
- `apps/tv/src/main/res/values/transport.xml`
- `apps/tv/src/main/res/drawable/transport_button.xml`

- `apps/tv/src/main/kotlin/os/yaai/tv/PlaybackReadout.kt`
- `apps/tv/src/main/kotlin/os/yaai/tv/PlaybackChoices.kt`
- `apps/tv/src/test/kotlin/os/yaai/tv/PlaybackControlsTest.kt`
- `apps/tv/src/main/res/layout/playback_choice.xml`

- `apps/tv/src/main/kotlin/os/yaai/tv/PlayerStrip.kt`
- `apps/tv/src/main/kotlin/os/yaai/tv/SeekPreview.kt`

- `apps/tv/src/android.rs`
- `apps/tv/src/youtube.rs`

- `packages/player/src/transport.rs`
- `apps/tv/src/main/res/layout/playback.xml`
- `apps/tv/src/main/kotlin/os/yaai/tv/HomeActivity.kt`

- `packages/ui-gpui/src/youtube/overlay.rs`
- `apps/tv/src/main/res/drawable/playback_heading.xml`
- `apps/tv/src/main/res/drawable/chat_overlay.xml`
- `apps/tv/src/main/res/drawable/chat_beside.xml`
