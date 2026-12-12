---
description: Adjust the active viewer’s preferences in a dedicated Settings destination.
tags: [screens, tv]
---

# TV settings

## Name

Settings, a full-screen destination from [[screens/tv-home.screen]].

## Description

Review and change this viewer’s preferences. Keep device settings reachable without an account.

## View

```text
Current section       Preference                 Current value
                      Next preference            Current value
                      Subsection
```

## Data

Use the active viewer’s saved preferences. Keep device language and preferred subtitle language separate.

## States

At the root show the viewer and available sections. Inside a group expose current values.
Inside a choice list mark the saved value separately from focus. Show slow saves in the current page. Back can leave while storage finishes. On failure offer retry or cancellation in the same column.

## Lifecycle

Retain the calling collection while inside Settings. Close the stack on a new Home request.
Discard late completions for a closed page or a previous viewer.

## Props

Viewer, saved preferences, available destinations and return focus.

## Events

Open a group, choose a value, toggle a switch, edit a category, switch viewer or open device settings.

## Hooks and callbacks

Save one replacement for the active viewer. Apply a successful change immediately and keep the
edited row focused. Cancelling a choice leaves the saved value intact.

## Behaviours

Open Appearance for scale, density, material, motion and primary color. Preview each color while browsing. Confirm to save for this viewer alone or go Back to discard the preview. Open Playback for speed and subtitles.
YouTube has separate community choices. Home categories retains ordering, visibility and naming.
Use the existing viewer and library flows to change profile or access connected services.
Reach common switches in one activation within their group. Show a choice list for other values.

## Navigation

Enter from Settings in [[screens/tv-home.screen]]. Back returns from a choice to its preference,
then to the originating group, then to the calling screen. Device settings opens the system destination.

## Input and accessibility

Up and Down move within the current list. OK activates the focused row. Back or Left returns one level.
Pointer input invokes the same action. Announce section changes, names, values and checked state.
Keep underlying content out of focus and accessibility traversal.

## Covers

- `apps/tv/src/main/kotlin/os/yaai/tv/SettingsPage.kt`
- `apps/tv/src/main/kotlin/os/yaai/tv/ViewerSettings.kt`
- `apps/tv/src/main/res/layout/settings_page.xml`
- `apps/tv/src/main/res/layout/setting.xml`
