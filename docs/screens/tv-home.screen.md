---
description: Start a TV session, open installed applications and recover access to the system.
tags: [screens, tv]
---

# TV Home

## Name

TV Home, root screen.

## Description

Start at the main navigation. Installed television applications and device controls stay available without a connection or profile.

## View

```text
 yaai.os                 [Apps]    YouTube    Library    Search    Queue    Settings    Original Home

 Applications
 [icon and name] [icon and name] [icon and name] ...
 [icon and name] [icon and name] [icon and name] ...
```

### Typography

Use [Allo Variable 1.2.4](https://allo.joshpuckett.me/) under the bundled SIL Open Font License. Set the wordmark at weight 820, headings at 660 and interactive labels at 570. Use optical sizes matched to the role with moderate roundness. Keep system glyph fallback for unsupported scripts. Preserve caption styling separately.

### Queue

Open [[screens/tv-queue.screen]] for the current viewer. Hold OK on a media tile to add it to the queue. Menu and Info provide shortcuts on remotes that deliver these keys.

### Library

Library opens a profile picker, including an option to create a named profile. Selecting a viewer drops all previous media sessions and clears the old grid before loading that profile. Before the first personal feed, require a viewer choice when several profiles exist. The development YouTube handoff belongs only to the original profile. Never silently carry it to another viewer. See [[specs/tv-library.spec]].

Pick Plex or Jellyfin. If disconnected, pair through the provider's short-lived code screen. Never store a pairing code. Back cancels pairing. For a connected server browse libraries, open folders, use search or resume and return to the same selection. Show more extends the collection without replacing prior items. Keep server choices and sign-out in the library menu.

Keep card widths and row alignment stable even if fewer than five results load. In an empty folder, keep Library focused and let Back return to the parent collection. Omit a folder only if the source explicitly reports zero children.

## Data

Read launchable TV activities from the system on entry. Omit this launcher, deduplicate activities by package and sort by display name. Resolve the original Home separately, excluding this app.

## States

Keep navigation operable while loading. Show a translated status when loading, empty or unavailable. Apps retries discovery. On a failed launch keep focus and offer another choice.

## Lifecycle

Refresh after returning from another application. Preserve the selected package if present. Return to Apps when it disappears or a new Home request arrives. Discard obsolete responses.

## Props

The system supplies the application list, display names, icons and system destinations.

## Events

Receive directions, activation, Back, Home and discovery results. Emit discovery or explicit launch requests.

## Hooks and callbacks

On resume request discovery. Accept only results for the current request. Leave selection unchanged on departure.

## Behaviours

**Browse**  
Left and Right move within the row. Up and Down move between rows, clamping the column in a short final row. Down from Apps enters the grid. Up from the first row returns to Apps.

**Return**  
Back in the grid focuses Apps. Back at the top focuses Apps and stays on Home.

**Activate**  
OK on an application opens it. Settings opens device settings. Original Home opens the system launcher without changing defaults. OK on Apps refreshes the list. YouTube opens the configured Home feed. Down enters the video grid, Back returns to the active tab.

## Navigation

YouTube opens [[screens/youtube-home.screen]] for the configured account and returns to the same control.

- Reached from: system Home or app launcher.
- Leads to: installed apps, device settings or the original system launcher.
- Parent: none.
- Child subviews: [[screens/tv-search.screen]] and [[screens/now-playing.screen]] for a selected music track.

## Input and accessibility

Use four directions, OK and Back as above. Pointer activation selects the same target. Identify buttons by name, expose selection, keep the focused row visible and use a contrasting filled shape around focus.

## Covers

- `apps/tv/src/lib.rs`
- `apps/tv/src/android.rs`
- `apps/tv/src/main/`
