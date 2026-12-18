---
description: Browse ongoing Twitch and YouTube broadcasts for the current viewer.
tags: [screens, tv]
---

# Live

## Name

Live, a destination on [[screens/tv-home.screen]]. TV remains the channel guide.

## Description

Find a broadcast from a followed channel, return to a live channel or explore a game.
Only include explicitly connected services. Keep each service usable independently.

## View

```text
Viewer     Clock            Search Queue Home Library Videos Live TV Apps Settings
Home             Come back to
Following        [picture] [picture] [picture]
Categories        title     title     title
                 Following
                 [picture] [picture] [picture]
```

Follow [[architecture/vision]]. Keep the navigation in place, reserve artwork before fetch,
and use paper focus without changing card dimensions. Group title, author and source with
the picture. Separate credit fields with spacing. Preserve creator titles without adding bullets or dashes. Crop padded YouTube preview frames to fill 16:9. Game covers are portrait. Load visible and nearby art only.

## Data

Use current YouTube subscriptions and Live collections, Twitch followed and popular
broadcasts and game directory covers. On Home prefer games played by followed channels. In a game, put followed broadcasts first for Recommended for you, then preserve source order.
Come back to intersects recent playback with still-live results, newest first, per viewer. History determines order only. Verify Twitch logins through a current live lookup and YouTube video IDs against subscriptions or discovery. Exclude unconfirmed and ended rows. Recheck on return and every minute while browsing Home.
Record a return target only when playback reaches ready. Keep up to 50 recent source identities per viewer on this device. Recheck Twitch channels against the live directory and YouTube videos against current feeds. Forget the affected entries on disconnect.
Never include scheduled streams, recordings or promoted rows.

## States

When both services are disconnected and checks have settled, replace empty collections with the setup view from [[screens/tv-home.screen#Getting started and recovery]]. Offer Twitch and YouTube side by side. Left and Right choose a service, Up or Back returns to navigation.

| State   | When             | What the user sees                 |
| ------- | ---------------- | ---------------------------------- |
| Loading | Requests pending | Navigation and loading feedback    |
| Empty   | No matches       | Empty result or connection actions |
| Error   | Source failed    | Retry and any successful rows      |
| Ready   | Matches          | Shelves or selected collection     |

## Lifecycle

Start independent source reads on entry. Publish useful results without waiting on slower
sources. Ignore replies after a viewer, category or request change. Keep focus on return
from playback. Release workers on destruction. Read secrets only on the account worker.

## Props

| Direction | Name      | Meaning                          |
| --------- | --------- | -------------------------------- |
| Receives  | Viewer    | Owner of grants and recent items |
| Returns   | Selection | Source and broadcast identity    |

## Events

| Direction  | Event  | Payload         | When                      |
| ---------- | ------ | --------------- | ------------------------- |
| Listens to | Loaded | Source and rows | A request settles         |
| Fires      | Watch  | Broadcast       | Viewer activates a stream |

## Hooks and callbacks

On entry restore grants. On connection show a short-lived device code and allow cancellation.
Forget the selected viewer’s Twitch credentials on disconnect.

Focusing Live in navigation prefetches its sections. Holding focus on a broadcast for 350 ms prepares its playback plan. See [[specs/tv-prefetch.spec#Intents]].

## Behaviours

Show a broadcast once across Home shelves by service and broadcast ID. Prefer Come back to, then Following, Popular and Discovery. Keep focus on the same broadcast if it moves. Standalone collections remain complete.

When live YouTube and Twitch titles match after folding case and whitespace, show one card and ask which source to play on activation. Label each choice with service and channel. Keep the original playback record for each. Back closes the picker without playback. Single sources open directly. Never group recordings or categories by name.

Apply the viewer’s Live shelf order to Home only. Preserve the focused item when rows move.

**Browse** — Select Home for shelves, Following for live subscriptions across sources,
or Categories for the game directory. Refresh retries the sources.
On Live, Home and Videos, put the current audience in the same rounded red badge at the bottom trailing corner of broadcast thumbnails. Use Live when no count is available. Keep category covers unbadged.

**Remove from Come back to**

Hold OK on a return card or long press it to open a channel menu. A short press still plays. Back cancels. Remove the Twitch channel or YouTube broadcast from this viewer’s returns until watched again. Preserve Following and the provider’s own history. Focus the nearest remaining card or the sidebar when empty.

**Explore** — Open a category to see its cover and broadcasts. Filter by language.
Choose Recommended for you, viewers high to low, viewers low to high or recently started.
Keep filters local to the selected category.

**Watch** — Open a YouTube or authorized Twitch broadcast in [[screens/youtube-playback-controls.screen]].
Offer Twitch chat using the same discussion panel. If Twitch video is unavailable, explain why and offer chat. Never launch another application.
Play the signed public Twitch stream as delivered, including provider-inserted breaks. A provider refusal offers Retry and Chat.

For every broadcast, including those opened from Videos, below the playing title show the channel and current audience with spacing. Use the feed value during startup and refresh from the same broadcast every 30 seconds during playback. Use provider wording for YouTube and locale-formatted numbers for Twitch. Keep the last known count through transient failures. Ignore late replies and stop polling when leaving the player.

**Return** — Back closes the current choice, leaves game detail or restores the sidebar
and navigation. A failed connection leaves the other source available.

## Navigation

Open [[screens/service-pairing.screen]] when a service issues a TV code.

- Reached from and parent: [[screens/tv-home.screen]] via Live.
- Leads to: [[screens/youtube-home.screen]] for setup and [[screens/youtube-playback-controls.screen]] for playback.
- Child subviews: category detail within the same collection.

## Input and accessibility

| Input             | Mapping                                       |
| ----------------- | --------------------------------------------- |
| Remote            | Directions navigate, OK chooses, Back returns |
| Keyboard          | Arrows, Enter and Back                        |
| Gamepad           | Direction pad, select and back                |
| Touch and pointer | Activate the same named controls directly     |

Start on Home in the sidebar. Name focused actions and distinguish active choices from focus.

### References

- [SmartTV Client for Twitch](https://github.com/fgl27/SmartTwitchTV)
- [S0undTV](https://github.com/S0und/S0undTV)

## Covers

- `apps/tv/src/main/kotlin/os/yaai/tv/ServiceSetup.kt`

- `apps/tv/src/androidTest/kotlin/os/yaai/tv/StreamsCheck.kt`
- `apps/tv/src/broadcasts.rs`
- `apps/tv/src/youtube/home.rs`
- `apps/tv/src/main/kotlin/os/yaai/tv/HomeActivity.kt`
- `apps/tv/src/main/kotlin/os/yaai/tv/StreamsPage.kt`
- `apps/tv/src/main/kotlin/os/yaai/tv/StreamsState.kt`
- `apps/tv/src/main/kotlin/os/yaai/tv/StreamsRows.kt`
- `apps/tv/src/main/kotlin/os/yaai/tv/StreamsArt.kt`
- `apps/tv/src/test/kotlin/os/yaai/tv/StreamsTest.kt`
