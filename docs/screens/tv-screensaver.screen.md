---
description: Show NASA images and Dusk scenes while the TV is idle.
tags: [screens, tv]
---

# TV screensaver

## Name

Screensaver

## Description

Let the viewer glance at the time and current playback without leaving their place.

## View

Show a NASA image or a locally rendered [[screens/dusk.screen]] scene against black. Use Allo for the overlays. Set text and symbols to 90% opacity so the background shows through. Start the clock at the top right. With each new picture or scene, move to the top left, bottom left, bottom right, then repeat from the top right. If a replacement takes longer than a minute, keep moving the overlays once a minute until it arrives.

Alternate playback details between bottom right and bottom left on each change. Show the music or TV symbol and title, with Paused underneath only while paused. Omit absent media. At the bottom left in smaller type (13sp, up to two lines), show the NASA photo’s photographer and any distinct creator credit when available. Hide the credit for other scenes and uncredited photos. When the clock occupies the bottom left, move the credit to the bottom right.

## Data

Choose NASA or Dusk with equal probability on each appearance and each rotation. Either can repeat. For each Dusk scene pick a fresh seed and one of Flow, Orbit, Dunes, Facets or Nebula. Use the active viewer’s primary colour from Settings as the main palette colour. For idle and Preview, read the saved profile colour when the screensaver opens. Add two to five random colours per seed. Keep those colours when focus changes. Apply warmth to the accents so the main colour stays recognisable. On the picker follow the hovered or focused profile without resetting the scene. For Add, use the active colour or theme default. Keep the seed fixed through the dissolve. Vary Bend and Whirl slowly. Let individual stars brighten and dim by at most 2% without moving or changing the rest of the scene. If rendering falls behind, reduce only the animated scene resolution. Keep overlays at interface resolution. In the screensaver, change scenes every 30 seconds. With reduced motion, switch between still frames without a dissolve. Keep other reduced-motion backdrops still. If the renderer fails, use NASA. If NASA fails, retry the draw after a delay.

Draw whole percentages within these inclusive ranges. Film grain 12–19, grain size 1–8, contrast 25–70, warmth 30–85, saturation 35–80, exposure 30–60 (30–40 for Dunes), vignette 10–55 and black point 40–70. Master speed ranges from 10 to 20, or 35 to 60 for Facets.

For NASA, prefer photographs of planets, moons, stars, galaxies, nebulae and black holes from the NASA Image and Video Library. Rotate subjects across and beyond the Solar System, including Earth. Fetch current renditions directly from the NASA API using visually reviewed astronomy IDs. Exclude people, interiors and laboratories. Allow scientific visualizations of black holes. Keep the previous frame or dark canvas if no image qualifies. Skip images with visible black bars baked into the frame. Require both source dimensions to meet or exceed the active TV output mode, including when the interface renders at a lower resolution. Check decoded bounds even if the catalogue omits dimensions. Never send viewer information.

## States

Normal, dimmed, screensaver. With no picture, keep the time and media on black. Hold a good frame through network errors.

## Lifecycle

Count inactivity only while the app has focus. Exclude playing or loading video. Allow music and paused playback. Keep the display awake and rotate scenes without a time limit while the screensaver is visible. Stop on viewer input, focus loss or video resume. Honour manual sleep and the sleep timer.

If Android reclaims the foreground app and restarts Home during the same boot, resume the screensaver before opening the profile picker. On dismissal follow the normal Home entry rules. Save only the boot number while the screensaver is visible. A reboot or an explicit app launch starts normally.

Check each photograph against the physical output mode, then decode for the visible canvas with room for the pan. Release the outgoing photograph after the dissolve.

## Props

Idle delay, dimming, motion preference, local time and playback.

## Events

Input resets the timer. Preview starts immediately. Refresh playback while visible.

## Hooks and callbacks

Discard late photos on dismissal. Keep fetching and decoding off the interface thread.

## Behaviours

When enabled, fade the interface down over the last ten seconds before the chosen delay. Dissolve between ready images over four seconds. During each position change, fade all overlays out over two seconds, move them and replace the credit while invisible, then fade them back in over two seconds. With reduced motion switch the overlays immediately. Fill the display edge to edge throughout each move and dissolve, cropping excess without borders. Alternate native pixel crops and centred cover crops with gentle zooms, opposing pans, diagonal drift and moves toward an off-centre detail. Preserve proportions, never magnify past native size or blur. With reduced motion hold a still cover crop and omit movement.

## Navigation

Dismiss to the prior focus, including Preview in [[screens/tv-settings.screen]].

## Input and accessibility

Consume the waking key or pointer gesture. Keep text legible over bright scenes. Honour the system clock format.

## Covers

- `apps/tv/src/main/kotlin/os/yaai/tv/DuskScene.kt`
- `apps/tv/src/main/kotlin/os/yaai/tv/DuskView.kt`
- `apps/tv/src/main/res/raw/dusk.frag`

- `apps/tv/src/main/kotlin/os/yaai/tv/HomeActivity.kt`
- `apps/tv/src/main/kotlin/os/yaai/tv/LivePlayback.kt`
- `apps/tv/src/main/kotlin/os/yaai/tv/LiveTv.kt`
- `apps/tv/src/main/kotlin/os/yaai/tv/OrbitPhotos.kt`
- `apps/tv/src/main/kotlin/os/yaai/tv/Screensaver.kt`
- `apps/tv/src/main/res/layout/screensaver.xml`
- `apps/tv/src/main/res/drawable/orbit_shade.xml`
- `apps/tv/src/test/kotlin/os/yaai/tv/ScreensaverTest.kt`
- `apps/tv/src/androidTest/kotlin/os/yaai/tv/DialogueCheck.kt`
