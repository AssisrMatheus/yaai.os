---
description: Show NASA images while the TV is idle.
tags: [screens, tv, old]
superseded_by: '[[screens/tv-screensaver.screen]]'
commit: 415ea575
---

# TV screensaver

## Name

Screensaver

## Description

Let the viewer glance at the time and current playback without leaving their place.

## View

A photograph against black. Set the clock, title and state in Allo. Local time in the upper right. At lower left, show a music or TV symbol and the current title, with Paused underneath only while paused. Omit absent media.

## Data

Only after selecting a delay, enabling the app backdrop or requesting a preview, sample the whole NASA Image and Video Library at runtime. Include every subject, mission, centre and creator. Require both source dimensions to meet or exceed the active TV output mode, including when the interface renders at a lower resolution. Check decoded bounds even if the catalogue omits dimensions. Never send viewer information.

## States

Normal, dimmed, screensaver. With no picture, keep the time and media on black. Hold a good frame through network errors.

## Lifecycle

Count inactivity only while the app has focus. Exclude playing or loading video. Allow music and paused playback. Stop on focus loss or video resume. Leave Android power management in charge of sleep.

## Props

Idle delay, dimming, motion preference, local time and playback.

## Events

Input resets the timer. Preview starts immediately. Refresh playback while visible.

## Hooks and callbacks

Discard late photos on dismissal. Keep fetching and decoding off the interface thread.

## Behaviours

When enabled, fade the interface down over the last ten seconds before the chosen delay. Dissolve between ready images over several seconds. Alternate native pixel crops and whole frames with gentle zooms, opposing pans, diagonal drift and moves toward an off-centre detail. Preserve proportions, never magnify past native size or blur. With reduced motion hold a still photograph and omit movement.

## Navigation

Dismiss to the prior focus, including Preview in [[screens/tv-settings.screen]].

## Input and accessibility

Consume the waking key or pointer gesture. Keep text legible over bright scenes. Honour the system clock format.

## Covers

- `apps/tv/src/main/kotlin/os/yaai/tv/HomeActivity.kt`
- `apps/tv/src/main/kotlin/os/yaai/tv/LivePlayback.kt`
- `apps/tv/src/main/kotlin/os/yaai/tv/LiveTv.kt`
- `apps/tv/src/main/kotlin/os/yaai/tv/OrbitPhotos.kt`
- `apps/tv/src/main/kotlin/os/yaai/tv/Screensaver.kt`
- `apps/tv/src/main/res/layout/screensaver.xml`
- `apps/tv/src/main/res/drawable/orbit_shade.xml`
- `apps/tv/src/test/kotlin/os/yaai/tv/ScreensaverTest.kt`
- `apps/tv/src/androidTest/kotlin/os/yaai/tv/DialogueCheck.kt`
