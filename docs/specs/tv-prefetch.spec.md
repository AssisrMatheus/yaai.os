---
description: Which content TV loads before the viewer asks for it, when each read starts, how its result is handed over and what bounds it.
tags: [specs, tv, performance]
---

# TV prefetch

TV reads the content a viewer is most likely to open next while they are still deciding, so the open itself shows
loaded content. It reproduces `INV-UI-009` and the prefetch rules in [[best-practices/navigation.rules]].

## Rules

A **prefetch** is a read started by a focus or hover intent instead of an activation. It never changes what is on
screen, never records history, and its result is used at most once.

### Intents

Each row names the control that holds focus or hover and the read it starts. Start the read as soon as the control
takes focus. A newer intent of the same kind replaces a queued one and leaves a running read to finish.

| Focus or hover on                                 | Prefetch                                                                |
| ------------------------------------------------- | ----------------------------------------------------------------------- |
| A profile on the profile page                     | The destination its selection opens: Home, Library, Videos or Live      |
| A navigation tab                                  | That tab's first page, then the first page of the next tab to its right |
| A collection in the Videos or Library list        | The collection below it                                                 |
| A card in a shelf that has more results           | The shelf's next page, shown once focus is within a screen of its end   |
| A card in a paged YouTube grid                    | The next vertical page, shown once focus reaches the last two rows      |
| A YouTube recording or broadcast, held for 350 ms | Its playback plan, then the opening bytes of a recording                |
| A Twitch broadcast, held for 350 ms               | Its playback plan                                                       |

Prefetch Home, Library, Videos and Live. Search, Queue, Apps, Settings and TV read only device data and need none.
Skip a tab the viewer is already on. Skip a read whose service has no grant for that profile.

The profile page opens with one profile already in focus. Prefetch that profile's destination when the page appears,
without waiting for focus to move. A tab that still holds focus after its screen opens prefetches the tab to its right.

A profile that is not selected can only be prefetched from the profile page. Selecting any other profile discards it.

### Handover

- The first activation that asks for the same content takes the prefetched result and removes it. A running prefetch
  is joined, never repeated.
- A prefetched result expires 60 seconds after it arrives. A prepared YouTube recording expires after five
  minutes and a Twitch playback plan after two.
- An activation for different content never waits for a prefetch. Cancel a queued prefetch and let a running one
  finish in the background or abort within 50 ms.
- A write by the viewer (rating, Watch later, history removal, watched state, subscription) discards every
  prefetched result of that service for that profile.
- A failed prefetch stores nothing and shows nothing. The activation then reads normally and reports its own failure.
- Returning to a screen still refreshes it: a result taken once is gone, so the next open reads again.

### Library worker

- Keep one spare set of Plex and Jellyfin sessions beside the selected viewer's. It belongs to one profile, runs
  prefetches only, and is never reachable by an action from the screen.
- A `warm` request names the profile, the route (`home` with its shelf, or `catalog` with its section) and a
  prefetch generation. It starts the same read the route would start, on the spare sessions.
- When the matching route is requested, the spare sessions become the viewer's sessions and the previous ones become
  the spare. Requests carrying the route's own generation resolve against the prefetched one.
- Never hand over while the viewer's sessions hold a playback timeline. Read normally instead.
- Selecting the spare's profile promotes it. Replacing or dropping a set of sessions never blocks the library worker
  on a network read.
- A section prefetch reuses the selected viewer's settled category list. Without one it does nothing.

### YouTube worker

- A read-ahead buffer belongs to one signed-in account. It holds responses keyed by a digest of endpoint and request
  body, never by a credential, at most 16 at a time.
- Prefetch actions run the same client reads as the route and leave the displayed order, cursors and discovery
  membership untouched. Route reads take a matching response from the buffer before using the network.
- A prefetch for a profile other than the worker's current one opens a spare account that the next action for that
  profile adopts.
- A prepared recording keeps the validated inventory, tracking session and resume point from one signed TV player
  read. Play for the same video reuses them without another read. Preparing never reports progress, so it creates no
  watch record ([[specs/youtube-source.spec#Playback history]]).

### Opening bytes

- After a recording is prepared, read its first ranges into memory through the public media transport: up to 6 MiB of
  the selected video stream and 2 MiB of its audio, for one recording at a time.
- The player serves a request from these bytes only when the stream identity matches and the bytes cover the whole
  requested range. Any other request uses the network unchanged.
- Drop the bytes when another recording is prepared, when the profile changes, when the app leaves the foreground
  and after five minutes. A range still being read when the player asks for it comes from the network.
- Never prefetch media bytes for a broadcast, a library title or a station. Library playback is resolved on
  activation only, and library folders page on request ([[specs/tv-library.spec#Unified Library]]). A station
  already previews in the guide ([[screens/live-tv.screen]]).

### Limits

- At most one prefetch runs per worker. No prefetch starts during playback.
- Live reads its Twitch sections through the same single-use handover, kept by the Twitch account for the selected
  viewer only.
- A prefetch never shows a loading state, a toast, a status text or an error.
- Card artwork keeps its own nearby-rows loading in [[screens/tv-home.screen]].

## Covers

- `apps/tv/src/library/bridge.rs`
- `apps/tv/src/library/warm.rs`
- `apps/tv/src/main/kotlin/os/yaai/tv/HeadStart.kt`
- `apps/tv/src/test/kotlin/os/yaai/tv/HeadStartTest.kt`
- `apps/tv/src/youtube.rs`
- `apps/tv/src/youtube/ahead.rs`
- `packages/youtube-source/src/read_ahead.rs`
- `apps/tv/src/main/kotlin/os/yaai/tv/Prefetch.kt`
- `apps/tv/src/test/kotlin/os/yaai/tv/PrefetchTest.kt`
- `apps/tv/src/main/kotlin/os/yaai/tv/TwitchAccount.kt`
- `apps/tv/src/main/kotlin/os/yaai/tv/HomeActivity.kt`
- `apps/tv/src/main/kotlin/os/yaai/tv/ProfilePage.kt`
- `apps/tv/src/main/kotlin/os/yaai/tv/StreamsPage.kt`
- `apps/tv/src/main/kotlin/os/yaai/tv/VideoSurface.kt`
- `apps/tv/src/youtube/home.rs`
