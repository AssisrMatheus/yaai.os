---
description: Listen to a library track, read its credits and control playback from the remote.
tags: [screens, music, tv]
---

# Now Playing

## Name

Now Playing, a full-screen subview of TV Home.

## Description

Keep the record sleeve and track credits in view while music plays. Use a quiet backdrop drawn from the sleeve, a large title and a persistent playback clock.

## View

```text
|                               |
|   +----------+    artist      |
|   |  sleeve  |    track title |
|   |          |    album       |
|   +----------+                |
|   ======------------------    |
|   Pause    0:25 / 3:47    Up  |
```

## Data

Use the selected recording, album, credited performers and artwork from the active library. Keep private artwork within this playback. Use only the engine clock for elapsed and buffered time.

## States

Show title and opening status immediately. Reserve the square before the image arrives. A missing cover uses a typographic initial. Missing credits take no space. Playback errors offer Retry and Back.

## Lifecycle

Show on a music selection, including resume. Keep transport visible. Closing playback releases artwork, cancels pending work and restores the selected recording.

## Props

Receive an active track and the current viewer's playback session. Return the focused recording when closed.

## Events

Listen for playback state, position, and cover arrival. Send playback and cancellation requests. Ignore updates for any replaced session.

## Hooks and callbacks

Report observed playback to the library. Load the sleeve separately so it cannot delay sound.

## Behaviours

**Listen**  
OK activates the focused icon. Up focuses the timeline for five-second steps, and Down returns to the icons. Back cancels a seek or closes a picker before leaving playback.

Keep the shared slim track below the sleeve and lyrics. Let the play control lead the row beside the elapsed and total clock, with lyrics or credits and queue grouped at the opposite edge. During a seek, keep the artwork in place and show the proposed time and negative remaining time above the larger handle without a video frame. Changes are immediate at every motion setting.

**Follow lyrics**  
The lyrics icon toggles lyrics while listening. Keep the sleeve and transport fixed. Replace credits with the active line, highlight and underline the current word only with real word timings, and show line progress when timing permits. Derive the selection from the playback clock on every update, including pauses and seeks. Show loading, an instrumental gap or unavailable timed lyrics without interrupting sound. Back closes lyrics before leaving playback.

Keep the previous and upcoming phrases legible above and below the current words. Use the ordered cue identity even for repeated phrases. Move the stack vertically when crossing an adjacent cue, leaving the transport and progress indicator stationary. Jump directly on distant seeks or with reduced motion. Keep the current phrase prominent and preserve blank intervals.

**Choose what plays next**

On a track without a loaded collection, offer other tracks from the same verified album when available.

Down from the icons opens the shared playback choices in [[screens/youtube-playback-controls.screen#Android TV]]. Place the queue above related tracks and keep music and any active lyrics running. Back restores the icon, leaving lyrics open. Elapsed time and buffer follow the player independently of credits, lyrics and actions.

## Navigation

- Reached from and returns to [[screens/tv-home.screen]].
- Uses the shared transport described by [[screens/youtube-playback-controls.screen]].

## Input and accessibility

Keep text readable independent of artwork. Expose the current title, artist, album, transport action and clock. The decorative sleeve does not add another focus stop.

## Covers

- `apps/tv/src/main/kotlin/os/yaai/tv/PlaybackReadout.kt`
- `apps/tv/src/main/kotlin/os/yaai/tv/PlaybackChoices.kt`
- `apps/tv/src/test/kotlin/os/yaai/tv/PlaybackControlsTest.kt`
- `apps/tv/src/main/kotlin/os/yaai/tv/HomeActivity.kt`

- `apps/tv/src/main/kotlin/os/yaai/tv/NowPlaying.kt`
- `apps/tv/src/main/res/layout/recording.xml`
- `apps/tv/src/main/res/values/verse.xml`
- `apps/tv/src/test/kotlin/os/yaai/tv/DiscussionTest.kt`
