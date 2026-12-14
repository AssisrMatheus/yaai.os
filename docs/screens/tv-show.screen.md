---
description: Browse a show and its seasons from TV Library.
tags: [screens, tv]
---

# TV show

## Name

Show details

## Description

Explore a series before choosing a season or episode.

## View

Keep the series title, available description and artwork above its seasons. Show the season name above episode stills.

## Data

Read matched folders, summaries and playable children from [[specs/tv-library.spec]] for the active viewer.

## States

Loading, ready, empty or unavailable. Keep Back available in each state.

## Lifecycle

Invalidate the previous preview on entry. Discard results after leaving.

## Props

The selected show, its opaque folder path and the calling selection.

## Events

Receive children, move focus, open a child, request title actions or return.

## Hooks and callbacks

Only the current request may publish a page or start shuffled playback.

## Behaviours

From Recently added and recommended shows on Home, open the episode list directly. Sort by numeric season and episode across sources, with specials after regular seasons. Focus an unfinished episode with progress, otherwise the first unwatched episode. When all are watched, start at the first episode. Keep an explicit returning selection. Use series artwork for the Home card and episode stills for individual episodes.

Open a season to see its episodes. Play a matched episode from the preferred source. Hold OK to inspect a child, queue a playable item or shuffle. Shuffle plays the selected folder or, from a playable title, its current collection. Mix all playable members once, including later pages and nested folders. Keep seasons within their own boundaries. Previous retraces the same order. Next and automatic playback stop at the end. Offer watched and unwatched actions for the selected episode or whole season as in [[screens/tv-home.screen#Library]].

## Navigation

From [[screens/tv-home.screen]] via a series, Go to show or Full details. Back returns to the parent selection. Preserve the original collection or search and restore a matching focused card on return. A jump from an episode to its series always uses the series as the heading, regardless of the caller.

## Input and accessibility

Directions move through the grid, OK opens and Back returns. Expose title actions through the remote and pointer. Use named controls and the viewer’s text and motion preferences.

## Covers

- `apps/tv/src/library/catalog.rs`
- `apps/tv/src/main/kotlin/os/yaai/tv/CatalogLocation.kt`
- `apps/tv/src/test/kotlin/os/yaai/tv/CatalogLocationTest.kt`
- `apps/tv/src/main/kotlin/os/yaai/tv/HomeActivity.kt`
