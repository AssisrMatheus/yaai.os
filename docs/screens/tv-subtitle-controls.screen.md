---
description: Adjust subtitle look and timing during playback while the picture and subtitles stay visible.
tags: [screens, tv]
---

# TV subtitle controls

## Name

Subtitle controls, a compact panel subview of [[screens/youtube-playback-controls.screen]] on Android TV, opened from
More.

## Description

Fix subtitles without leaving the picture. The viewer changes timing, size, style and position and sees the result on
the live subtitles at once. Look changes become the viewer's saved subtitle preferences; timing belongs to the playing
media only.

## View

```text
+--------------------------------------------------------------+
|                                  Adjust subtitles            |
|                                  Timing    <  0.4 s later >  |
|                                  Reset timing                |
|                                  Size      <     100 %    >  |
|                                  Style     <     Clear    >  |
|                                  Position  <     Low      >  |
|                                                              |
|                 (picture keeps playing)                     |
|                                                              |
|              Live subtitles in the chosen look               |
|                                                              |
+--------------------------------------------------------------+
```

The panel sits in the upper end corner inside the TV safe area, never over the subtitle area. The picture is not
dimmed. Values use tabular numerals so the row never shifts while stepping.

## Data

- Look: the active viewer's subtitle preferences, the same values Settings edits ([[screens/tv-settings.screen#Subtitles]]).
- Timing: an offset for the current playback only, from 10 s earlier to 10 s later. A new media starts in sync. A
  track or quality change within the same playback keeps the offset.
- Timing applies to subtitles the app loads as text files, which covers YouTube captions and library subtitle files.
  Tracks the player decodes from inside the media keep their source timing.

## States

| State         | When                                        | What the user sees                                          |
| ------------- | ------------------------------------------- | ----------------------------------------------------------- |
| Ready         | subtitles are loaded from a text file       | every row adjustable                                        |
| Timing fixed  | the shown track is decoded inside the media | Timing reads Not adjustable, dimmed; Reset timing is hidden |
| In sync       | the offset is zero                          | Timing reads In sync; Reset timing is dimmed and inert      |
| Saving failed | a look change could not be stored           | the look stays applied for this playback; a short notice    |

## Lifecycle

Open from More. Hide the transport and heading while adjusting so subtitles use the full picture. Keep playback running and restore More on dismissal.
Every change applies to the live subtitles on the next frame. Store look changes 800 ms after the last change and when
the panel closes, as one save. Closing playback closes the panel. Discard a save reply for a previous viewer.

## Props

| Direction | Name   | Meaning                                                           |
| --------- | ------ | ----------------------------------------------------------------- |
| Receives  | look   | the viewer's saved subtitle look                                  |
| Receives  | timing | the playback's current offset, or none when it is fixed           |
| Returns   | look   | the final look to store, once, when it differs from the saved one |

## Events

| Direction | Event          | Payload        | When                                           |
| --------- | -------------- | -------------- | ---------------------------------------------- |
| Fires     | look changed   | the new look   | a size, style or position step                 |
| Fires     | timing changed | offset in ms   | a timing step or reset                         |
| Fires     | look stored    | the final look | 800 ms after the last look change, or on close |

## Hooks and callbacks

The playback host applies a look to the live subtitle view and its size, applies the offset to the loaded subtitle
track and stores the look through the viewer's preferences save.

## Behaviours

**Step timing**
Left makes subtitles earlier and Right makes them later, by 0.1 s. Holding the key keeps stepping; after ten repeats
each step is 0.5 s. The value and the live subtitles change on the same frame, while playing or paused.

**Reset timing**
OK on Reset timing returns to In sync and moves focus to Timing. It is inert while already in sync.

**Step a look value**
Left and Right cycle size (80, 100, 120 %), style (Clear, Outline, Shaded) and position (Low, Raised). The ends of
size stop instead of wrapping; style and position wrap. The live subtitles restyle at once.

**Dismiss**
Back closes the panel, stores a pending look and returns focus to More.

## Navigation

- Reached from: More in [[screens/youtube-playback-controls.screen]]
- Leads to: none
- Parent: [[screens/youtube-playback-controls.screen]]
- Child subviews: none

## Input and accessibility

| Input             | Mapping                                                                           |
| ----------------- | --------------------------------------------------------------------------------- |
| Remote            | Up and Down move between rows, Left and Right step, OK resets timing, Back closes |
| Keyboard          | arrows, Enter, Escape                                                             |
| Gamepad           | D-pad, A, B                                                                       |
| Touch and pointer | the arrows on each row step once per click; Reset timing activates on click       |

Focus starts on Timing when it is adjustable, otherwise on Size. Focus does not wrap. Each row reads its name and
value, then announces new values politely as they change. Arrow glyphs show a hand cursor and a disabled look where a
value cannot move. Changes are instant, never animated, because they follow the remote.

## Covers

- `apps/tv/src/main/kotlin/os/yaai/tv/SubtitlePanel.kt`
- `apps/tv/src/main/kotlin/os/yaai/tv/SubtitleLook.kt`
- `apps/tv/src/main/kotlin/os/yaai/tv/RecordingCaptions.kt`
- `apps/tv/src/main/kotlin/os/yaai/tv/SubtitleTiming.kt`
- `apps/tv/src/test/kotlin/os/yaai/tv/SubtitleControlsTest.kt`
