---
description: Choose which YouTube channel supplies a viewer’s recommendations, saved videos and watch history.
tags: [screens, youtube]
---

# Choose a YouTube channel

## Name

Choose a YouTube channel, a full-screen choice in [[screens/youtube-library.screen]] and [[screens/tv-settings.screen]].

## Description

One Google account can include several YouTube channels. Choose the one to use for this viewer’s YouTube activity.

## View

Use the Vision Settings canvas with a centered heading, a large preview of the focused channel on the left and a scrolling glass list on the right. Respect the opaque panel preference. Keep the saved checkmark independent of focus.

```text
Choose a YouTube channel
(A)  Alex             ✓
     @alex
(S)  Studio
     @studio
```

## Data

List the available identities in provider order with a round avatar or fallback initial, name and handle when available. Mark the active channel.

## States

Show a loading message while fetching channels or saving a choice. Offer retry on failure without changing the saved choice.

## Lifecycle

Ask once after connecting, including when a previously connected viewer first opens Home or Videos without a recorded choice. After saving, skip the prompt on later visits and restarts. Dismissal leaves the current channel active and defers the prompt until another session. Disconnect clears the choice.

## Props

The connected viewer, available channels, current selection and calling screen.

## Events

Opening requests the list. Activating a channel saves it for this viewer and connection. Ignore stale responses after dismissal or a viewer change.

## Hooks and callbacks

Read and save off the main thread. On success discard previous recommendations and refresh the destination using the selected channel.

## Behaviours

Focus the active channel, or the first if none is marked. Scroll to keep focus visible. Selecting the active channel confirms it too. Back while browsing keeps the existing channel.

## Navigation

Continue to the original destination after connecting. When opened from Connected services → YouTube → Change channel, return to the YouTube row.

## Input and accessibility

Up and Down move focus. OK, Enter or a click selects. Back cancels before saving. Expose each name, handle and checked state together.

## Covers

- `apps/tv/src/main/kotlin/os/yaai/tv/HomeActivity.kt`
- `apps/tv/src/main/kotlin/os/yaai/tv/YouTubeChannelPicker.kt`
- `apps/tv/src/main/kotlin/os/yaai/tv/ViewerSettings.kt`
- `apps/tv/src/test/kotlin/os/yaai/tv/YouTubeChannelPickerTest.kt`
