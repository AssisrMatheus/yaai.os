---
description: Browse YouTube collections and manage saved videos and ratings on the signed-in account.
tags: [screens, youtube]
superseded_by: '[[screens/youtube-home.screen]]'
commit: pending
---

# YouTube Home

## Name

YouTube Home, a screen in the standalone YouTube proof of concept.

## Description

Browse the signed-in YouTube TV Home feed, revisit account history, explore Trending, or play a saved video. Read comments and change a video's rating or Watch later membership.

## View

```text
Home | History | Trending | Watch later
DeArrow [toggle]   SponsorBlock [toggle]    Sign out
Collection title
Video title    Play    Like    Dislike    Watch later    Comments
More
```

## Data

Home lists playable videos from the signed-in account’s YouTube TV Home shelves in provider order. Skip promotional shelves, non-video entries and repeated Home video IDs. Keep two videos with the same title when their IDs differ. History and Watch later show the account's collections in provider order. Trending loads on explicit selection. Comments belong to the selected video. Ratings and saved state come from the active account.

## States

Show loading while fetching a collection. Distinguish an empty collection, disabled comments and a failed request. Offer retry on failure. Keep the previous confirmed rating or saved state visible if a write fails.

## Lifecycle

On sign-in load Home. Refresh a collection when revisited. Discard stale responses after navigation or sign-out. Restore selection when playback ends.

## Props

Receives the authorised account and the playback controls from the surrounding app.

## Events

Selecting a collection requests its first page. More requests the next page. Playback progress updates the account's history. A confirmed account change refreshes affected entries.

## Hooks and callbacks

Playback reports progress for the active video. Sign-out clears displayed account data and cancels pending work.

## Behaviours

Select a collection to browse it. Activate Play to watch. Activate Like or Dislike to set the rating, or activate the selected rating again to clear it. Toggle Watch later to add or remove the selected video. Expand Comments to read and page through comments.

Enable DeArrow to use community titles and thumbnails where available, keeping the originals as fallbacks. Enable SponsorBlock to skip reported sponsor segments during playback. Service failures leave the video playable.

On TV, enable either service per viewer in Settings. Read community titles and frames independently of the original feed. Keep original artwork until a replacement decodes. Never start a lookup before opt-in. Start the sponsor lookup alongside playback and skip only during confirmed playback of a recording. Never skip on a live timeline. Signal a skip and allow seeking back. Cancel pending work on replacement or viewer change.

## Navigation

Enter after signing in through [[screens/youtube-library.screen]]. Back collapses comments or returns from a collection to Home. Back from Home exits. Sign out clears the account and returns to sign-in within the same window.

## Input and accessibility

Start focus on Home. Directional keys or remote directions move between controls without wrapping. Enter, remote OK, or a click activates a control. Escape and remote Back return. Show focus and expose each toggle's name and current state.

Moving the pointer over a playing video reveals [[screens/youtube-playback-controls.screen]].

### Android account check

The TV launcher restores the selected viewer’s grant on Home or explicit YouTube selection via [[specs/television-oauth.spec]]. When disconnected, selecting YouTube offers a short-lived device code, the verification address and cancellation. Poll at the provider interval and stop on dismissal, denial or expiry. Never show a code on automatic Home load. Offer disconnect with confirmation in the collection menu. Switching viewers drops previous account state before loading any new results. A worker restores the account and returns only video presentation data. Focus a title and open its account actions. Read the current rating before offering a change. Confirm a rating by reading the provider again. Open Watch later to read membership before offering Add or Remove. Verify the requested state on the provider before claiming success. Open Channel to inspect the owner, publication date and view count when available. Offer an explicit subscription change and confirm before unsubscribing. Open Playlists to see membership, choose a list, then explicitly add or remove the video. Verify both changes by reading the same target again. If the picker still shows the previous state after an accepted edit, show pending feedback. Recheck membership after 2, 5, 10 and 15 more seconds while the same surface and viewer remain active. Allow navigation during this wait. Never repeat the edit. Keep channel and playlist identifiers on the worker. During playback use the direct action icons for the current recording regardless of the originating collection. Discard late menus after playback closes or changes. Refresh an expired worker token once before continuing. Never automatically repeat an unconfirmed mutation. Back dismisses actions, then returns to launcher navigation. A failed load offers retry and never shows another user’s rows.

### TV collections

Keep collections visible to the left of the results. Mark the active collection independently from focus. Right returns to the results without replacing the current selection.

Use the remote Search key within YouTube, or select the active YouTube tab again to pick Home, Subscriptions, Watch later, History, Liked videos or Search. Open the system keyboard for an explicit term. Back cancels the picker or keyboard. Back from a grid focuses its tab, then returns from a collection to YouTube Home. Keep video artwork and optional community thumbnail work within the same nearby rows as the household grid. Release distant images without losing titles or paging state. When the worker has another page, a final Show more tile appends results in place. Keep the cursor private to this account and collection. Failed pagination leaves earlier titles available. Clear stale content on collection changes and ignore obsolete results.

### TV discussion

Open Comments from the video action menu or recording controls. On playback reserve the trailing side for the discussion, fitting the continuing video and captions in the remaining space. Read the selected comment and toggle its replies in place. Expand one thread at a time. Back collapses that thread and restores its parent before closing the discussion. Keep like changes explicit when available. A failed vote is unconfirmed. Load approaching pages without advancing focus. Distinguish disabled comments, empty results and request failure. Closing the discussion or replacing the video invalidates pending responses.

### TV playback

Play opens [[screens/youtube-playback-controls.screen]] on the native video surface. The selection stays on its video when the viewer cancels or returns. A failed stream offers retry. A late result must never start playback.

## Covers

- `apps/tv/src/youtube.rs`

- `packages/ui-gpui/src/youtube.rs`
- `packages/ui-gpui/src/youtube/home.rs`
- `packages/ui-gpui/src/youtube/protocol.rs`
- `packages/ui-gpui/src/youtube/state.rs`
