---
description: Inspect native TV components with local fixtures and the six remote keys.
tags: [screens, tv, development]
---

# Vision gallery

## Name

Vision gallery, development builds only.

## Description

Inspect the real TV controls without starting a provider session or saving viewer preferences. Pass a stored color name using `--es primary rose` to compare the same case with another viewer accent.

## View

A specimen uses the available screen. Direct entry chooses navigation, choices, settings, music, playback, initial Home loading, collection loading, buffering, pending playback rows (`shelf-loading`), empty rows (`shelf-empty`), failed rows (`shelf-error`) or lens. Settings uses the production stack with in-memory preferences and a requested locale.

## Data

Use local labels, fixed progress with past and future sponsor bands in the video specimen and a long mixed-script title. Never open household data.
The `comments` specimen shows local comments, emoji and inline replies beside the video specimen. Like actions affect only the fixture.
The `outage` specimen plays three minutes of locally generated stereo silence through the real player and timeline. Fail foreground and background source reads from second five through second thirteen. Show the source state, failed request count and playback state. Verify uninterrupted clock advancement while requests fail and resumed buffer growth after recovery. Use an isolated temporary internal cache and leave household storage and networking untouched.

The lens specimen uses the production navigation over a fixed local contrast chart. Compare glass, flat diffusion and opaque material at 90, 100 and 110 percent. Compare a 48 or 96 pixel sample width with optional separable smoothing. Moving repeats a horizontal pass over 180 frames. Reduced motion holds the image still.

## States

Navigation focus, selected choice with independent focus, fixed timed words (`lyrics`), paused or playing action and missing cover.

## Lifecycle

Launch a fresh activity at the requested case. Destroy the specimen on exit. No work survives the activity.
A development launch can override the interface locale for this activity alone.

## Props

The case name selects the initial example. Unknown names show navigation.

## Events

Directions, OK and Back.

## Hooks and callbacks

The playback action changes the local transport example. No decoder or session starts.

## Behaviours

Move through actual controls. Show the current saved choice when opening a list and allow cancelling.
The transport toggles between Play and Pause. Examples leave the real queue and preferences untouched.

## Navigation

Enter directly from development tools. Back closes a choice list and returns to navigation.
Back at the root exits. Compare [[screens/tv-home.screen]] and [[screens/now-playing.screen]].

## Input and accessibility

Left and Right move along navigation or transport. OK on a destination opens choices.
Up and Down move among choices. Retain production labels, selection and focus.

## Covers

- `apps/tv/src/debug/kotlin/os/yaai/tv/VisionGallery.kt`
- `apps/tv/src/debug/kotlin/os/yaai/tv/OutageSource.kt`
- `apps/tv/src/debug/AndroidManifest.xml`
