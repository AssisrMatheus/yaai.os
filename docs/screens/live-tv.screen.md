---
description: Browse channels and schedules without interrupting a broadcast.
tags: [tv, vision]
---

# Live TV

## Name

TV, opened from [[screens/tv-home.screen]].

## Description

Explore the selected profile’s channels first, with separate favourites and on-demand choices.

## View

Use the existing Home navigation, viewer and local clock. OK or Down on TV scrolls the navbar up out of view. Keep the shared Vision background, filter controls and icons, without a separate live badge. After the third station, scroll the feature and picture away together to show seven rows. Keep the filters visible and the broadcast running. Moving back above the fourth visible station, exploring a programme horizontally or returning to filters restores the feature. Reverse interrupted transitions from their current position and snap with reduced motion. TV stays active while browsing, including on return from playback. Keep the channel column fixed beside a time ruler. Align programme lengths with airtime, mark now and use warm paper for one focused target. Place the focused station, programme title, time, progress, synopsis and following programme on the left. On the right reserve a 16:9 picture above three timed rows. Use the viewer accent for elapsed time, a thin continuous line centred on the current time above every programme cell in both full and compact guides and a warm fill for focus. Use the same grid in a shallow overlay with video visible above it.

## Data

Use [[specs/live-tv.spec]] for the lineup, listings and saved choices.

## States

Use the same secure source form from [[screens/tv-settings.screen]]. During editing keep saved secrets out of the fields. Explain how to keep or replace values. Keep the form available on failed validation.

Offer source entry when disconnected. Distinguish loading, empty results, missing listings, failed playback and expired access. Allow refresh and replacement.

## Lifecycle

Restore preferences on profile entry. Update time while visible. Discard stale provider work after replacement. Release video on leaving TV.

## Props

Viewer, language, scale, materials, current time and playback state.

## Events

Receive direction, activate, return, pointer, text submission, source results, player events and reminder ticks.

## Hooks and callbacks

Opening TV requests the guide. After the initial selection settles start one muted preview with a pause control. With reduced motion, wait for explicit playback. Keep it while browsing. OK expands the selected stream, reusing it when possible. Back from a broadcast returns the picture to the guide. Choosing another destination stops the preview. A reminder names the programme and station and offers Watch or Cancel anywhere in the foreground app.

## Behaviours

Use dropdowns for collection, region, category, language and availability. Show the current choice and counts. Separate TV metadata with space, use localized words between times and omit decorative dots and dashes. Expose checked membership to assistive technology. Left from the station column jumps to the toolbar. Search by name or group. Select a channel heading for favourites, pin, versions and group membership. Create named groups from a station and toggle that station in several groups. The first toolbar dropdown offers each saved group alongside Channels, Favourites and On demand. Show only its members and preserve the group when opening a guide from playback. Keep Favourites one action away. Right on a highlighted named group in the collection or membership menu opens Rename group. OK retains its select or membership action. Allow renaming and deleting a group with confirmation before deletion. Removing a group preserves channels and other collections. OK on a future listing offers Notify me or cancellation. OK during video reveals the same Vision transport used for YouTube and Library. Use the shared icon strip, contextual tooltips, action focus, timeline, title and readout with TV-specific actions. Show the shared spinner and Buffering status while opening, rebuffering or stalled, including in the preview. Use the YouTube feedback slot above the timeline, never centred text. Keep compact guide rows clear of the spinner and status. Clear when video progresses, pauses, fails or ends. Do not cover the guide with fullscreen controls. Respect reduced motion. Show pause or resume, guide and jump to live for broadcasts, seeking only for seekable on-demand playback. Down opens the compact guide.

Keep a compact row of format badges on the playing picture when browsing and beside the title in playback controls. Prioritise resolution, frame rate, dynamic range and audio layout. Include the audio codec when space permits. Bind badges to playback even when focus moves to another station. Preserve provider quality labels in channel names. Hide badges with fullscreen controls and omit unknown values.

Left during playback opens a simplified switcher. Move vertically among stations, Right into a vertical schedule, Left to stations. Keep the playing picture above focused details on the right. Back returns to playback.

## Navigation

Back closes options, compact guide or player in order. Up from the filters or Back at the guide root returns focus to TV without hiding the listings. Down re-enters the guide. Selecting another destination replaces the guide. Exit returns to [[screens/tv-home.screen]].

## Input and accessibility

Up and Down move among stations, Left and Right between programmes and channel actions. OK selects. Pointer hover previews and click activates. Keep focus legible without scaling. Label fields and actions in the viewer’s language.

## Covers

- `apps/tv/src/main/kotlin/os/yaai/tv/PlayerStrip.kt`

- `apps/tv/src/main/kotlin/os/yaai/tv/StreamBadges.kt`

- `apps/tv/src/guide/menu.rs`
- `apps/tv/src/guide/view.rs`
- `apps/tv/src/main/kotlin/os/yaai/tv/LivePlayback.kt`

- `apps/tv/src/main/kotlin/os/yaai/tv/LiveGuide.kt`
- `apps/tv/src/main/kotlin/os/yaai/tv/LiveTv.kt`
