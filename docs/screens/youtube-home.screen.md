---
description: Browse YouTube collections and manage saved videos and ratings on the signed-in account.
tags: [screens, youtube]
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

Selecting a collection requests its first page. Approaching the end requests the next page. Playback progress updates the account's history. A confirmed account change refreshes affected entries.

## Hooks and callbacks

Playback reports progress for the active video. Sign-out clears displayed account data and cancels pending work.

Focusing a collection in the list prefetches the collection below it. Holding focus on a recording or broadcast for 350 ms prepares its playback, and a prepared recording also reads its opening bytes. See [[specs/tv-prefetch.spec#Intents]].

## Behaviours

Select a collection to browse it. Activate Play to watch. Activate Like or Dislike to set the rating, or activate the selected rating again to clear it. Toggle Watch later to add or remove the selected video. Expand Comments to read and page through comments.

DeArrow and SponsorBlock apply only to YouTube videos. Enable DeArrow to prefer community titles and thumbnails independently. On TV, show both original and community recording titles in sentence case without decorative emoji. Respect community capitalization markers, common acronyms and mixed-case names. Preserve readable text when cleanup would empty a title. Leave the source data intact. The accessible name follows the displayed title and retains the duration. Enable SponsorBlock to apply the playback rules in [[screens/youtube-playback-controls.screen#Android TV]] on TV and skip reported sponsors on desktop. Service failures leave the video playable.

On TV with DeArrow enabled, use the middle frame from YouTube for recording cards while awaiting a community thumbnail or when none is usable. A community frame always takes priority. If neither frame loads, keep the original artwork. Leave live artwork, other providers and cards with DeArrow disabled unchanged.

On TV, reserve a secondary line below the title on YouTube recording cards across Home, Videos, search and channel pages. Show the channel in a heavier weight with the relative upload time in the provider’s language. Separate metadata with whitespace alone, including in playback controls. Keep the age visible when shortening a long channel name. Include both in the accessible name, even after a community title arrives. Show available labels independently. Fill missing channel or upload age on visible feed cards without shifting the title. Omit unavailable values. Keep the same details on recommendations. Show recording views only in the active video’s playback controls. Live audience badges remain separate.

Use the same title formatting on YouTube channel videos, queue entries, playback headings and suggestions. Preserve the viewer's own queue order and each provider's stored title.

On TV, enable either service per viewer in Settings. Read community titles and frames independently of the original feed. Keep original artwork until a replacement decodes. Never start a lookup before opt-in. Start the sponsor lookup alongside playback and skip only during confirmed playback of a recording. Never skip on a live timeline. Signal a skip and allow seeking back. Cancel pending work on replacement or viewer change.

## Navigation

Enter after signing in through [[screens/youtube-library.screen]]. Back collapses comments or returns from a collection to Home. Back from Home exits. Sign out clears the account and returns to sign-in within the same window.

## Input and accessibility

Start focus on Home. Directional keys or remote directions move between controls without wrapping. Enter, remote OK, or a click activates a control. Escape and remote Back return. Show focus and expose each toggle's name and current state.

Moving the pointer over a playing video reveals [[screens/youtube-playback-controls.screen]].

### Android account check

The TV launcher restores the selected viewer’s grant on Home or explicit YouTube selection via [[specs/television-oauth.spec]]. When disconnected, selecting YouTube offers a short-lived device code, the verification address and cancellation. Poll at the provider interval and stop on dismissal, denial or expiry. Never show a code on automatic Home load. Offer disconnect with confirmation in the collection menu. Switching viewers drops previous account state before loading any new results. A worker restores the account and returns only video presentation data. Focus a title and open its account actions. Read the current rating before offering a change. Confirm a rating by reading the provider again. Save directly on Watch later. Verify the requested state on the provider before claiming success. Open Channel to inspect the owner and publication date when available. Offer an explicit subscription change and confirm before unsubscribing. Open Playlists to see membership, choose a list, then explicitly add or remove the video. Verify both changes by reading the same target again. If the picker still shows the previous state after an accepted edit, show pending feedback. Recheck membership after 2, 5, 10 and 15 more seconds while the same surface and viewer remain active. Allow navigation during this wait. Never repeat the edit. Keep channel and playlist identifiers on the worker. During playback use the direct action icons for the current recording regardless of the originating collection. Discard late menus after playback closes or changes. Refresh an expired worker token once before continuing. Never automatically repeat an unconfirmed mutation. Back dismisses actions, then returns to launcher navigation. A failed load offers retry and never shows another user’s rows.

### TV collections

On TV, append a Watch later shelf after the first page of Videos → Home. Keep it ahead of later pages unless the viewer saves another order. Show it even when the viewer hides that shelf on the main Home tab. Omit empty shelves. Keep the separate Watch later collection complete and leave Lives unchanged.

After Watch later on Videos → Home, append three shelves of recordings from the signed-in viewer’s YouTube Home recommendations, grouped by running time: Short form content up to 15 minutes, Medium form content above 15 and under 48 minutes, and Long form content from 48 minutes. Keep them in that order and preserve YouTube’s recommendation order within each shelf. Read a bounded set of additional recommendations once per Home load and never page these shelves. Leave out live broadcasts, recordings without a known running time and any video already on this Home. Omit an empty shelf and stay silent when the read fails. Keep them off the main Home tab and every other collection. The viewer reorders them with the other Videos shelves.

Offer Lives after Liked videos and before Search. Preview YouTube’s signed-in Live destination with its own shelves and paging, using the same focus and cancellation rules as Home. Mark a video live only when its tile confirms the broadcast is live.

Start on the collection list. Focus or pointer hover previews the highlighted feed in place. Cancel superseded reads on movement or departure. Search and Disconnect require activation. Keep list focus and its width while loading. Reserve the final heading and card geometry. While the list is open, use the first shelf name in the heading slot. Return it to the shelf on grid entry. OK or Right enters the loaded grid once, waiting for a nonempty result before sliding the list away. Empty and failed reads keep the list available. Back from the grid or Left at the first card expands the list and restores the collection. Keep the scrolled row behind the list background from the first frame of Back and restore the focused card fully inside the content insets on re-entry. Back from the list leaves YouTube. Keep native shelf names and horizontal rails alongside vertical video rows. Fetch more as focus approaches the end. Short OK plays immediately. Hold OK for actions. Watch later saves directly and reports the result. Channel opens a page with banner, avatar, subscription action, featured video, recommendations and latest uploads first. Place the TV banner at the top and the avatar beside the name. Soften and dim the channel background behind the scrolling shelves. Keep the banner sharp. Frame the focused thumbnail above its caption and leave space below the active row. If there is no separate background, use the full TV artwork when available. Omit missing images. After uploads, show a separate horizontal shelf for each public playlist the channel owns. Use its title and play videos in shelf order. Omit empty shelves. Back restores the source, including the selected avatar in [[screens/tv-search.screen]].

When Back closes the TV player or playback ends, return to the channel or Videos card that started playback. Keep the exact shelf and both scroll positions, even if the same video appears in another row or the player advanced to another video. Back again leaves the channel. Home and viewer changes clear this return destination.

On lower-end TVs, keep only the channel data and scroll positions during playback. Release its views and artwork. In channels and every Videos collection, reuse cards near the viewport as the viewer scrolls through grids, shelves and horizontal carousels. Preserve focus, page order, actions and scroll geometry.

### Watch history

On TV, hold OK on a YouTube recording in a collection, History, Home, Search, a channel or the related playback shelf to reach Remove from watch history. For a queued recording, open its occurrence in Queue and choose Remove from watch history. Holding OK in Queue or on the queue shelf removes that occurrence from the queue instead, as in [[screens/tv-queue.screen#Behaviours]]. Keep queue edits separate from watch history. Since watched markers can be missing, check membership on YouTube using the selected video ID. Preserve short OK for playback and normal queue actions. For a pointer or a remote without hold, select Manage history in Videos and activate a History card with OK to request removal. Show the mode in the heading and exit it when leaving the grid.

Confirm the title and YouTube watch history before sending anything. Cancel and Back leave the video alone. Show pending feedback and then a confirmed removal or failure. On success refresh a visible History collection and clear matching progress on other cards. Keep unrelated videos, queue occurrences and other viewers untouched. Discard late results after a viewer change.

### TV discussion

Open Comments from the video action menu or recording controls. On playback reserve the trailing side for the discussion, fitting the continuing video and captions in the remaining space. Read the selected comment and toggle its replies in place. Expand one thread at a time. Back collapses that thread and restores its parent before closing the discussion. Keep like changes explicit when available. A failed vote is unconfirmed. Load approaching pages without advancing focus. Distinguish disabled comments, empty results and request failure. Closing the discussion or replacing the video invalidates pending responses.

Use the live chat text size, row spacing and stable author colors for comments and replies. Keep publication time secondary and preserve line breaks, Unicode emoji and YouTube custom emoji with readable text fallbacks. Load only supplied YouTube images using the chat image policy in [[screens/youtube-playback-controls.screen#Android TV]]. Do not request a third-party catalogue for comments.

During playback put the chat placement control at the top right of Comments. Open beside the video. Up from the first message reaches the button. OK toggles overlay and side placement without closing replies or restarting playback. Down returns to the list. Use the same delayed tooltip and accessibility labels as chat. Omit placement when no video is open.

Keep each comment one vertical step. Indent replies beside a thread line. Keep the selected author's color legible inside a dark focus outline. Show Replies or Hide replies on the parent. When a vote is available, place its labeled thumb action at the trailing edge. Right focuses the thumb, OK activates it, and Left returns to the message. Up and Down move directly between messages. Touching a thumb acts only on its own comment.

### TV playback

Play opens [[screens/youtube-playback-controls.screen]] on the native video surface. The selection stays on its video when the viewer cancels or returns. A failed stream offers retry. A late result must never start playback.

## Covers

- `apps/tv/src/main/kotlin/os/yaai/tv/BrowseShelves.kt`
- `apps/tv/src/main/kotlin/os/yaai/tv/VideoWindow.kt`
- `apps/tv/src/main/kotlin/os/yaai/tv/ViewerSettings.kt`
- `apps/tv/src/test/kotlin/os/yaai/tv/BrowseShelvesTest.kt`

- `apps/tv/src/main/kotlin/os/yaai/tv/PlaybackChoices.kt`
- `apps/tv/src/library/bridge/queue.rs`

- `apps/tv/src/main/kotlin/os/yaai/tv/YouTubeCard.kt`
- `apps/tv/src/main/res/layout/youtube_card.xml`
- `apps/tv/src/test/kotlin/os/yaai/tv/YouTubeCardTest.kt`
- `apps/tv/src/main/kotlin/os/yaai/tv/YouTubeTitle.kt`
- `apps/tv/src/test/kotlin/os/yaai/tv/YouTubeTitleTest.kt`
- `apps/tv/src/main/kotlin/os/yaai/tv/QueueMenu.kt`

- `apps/tv/src/main/kotlin/os/yaai/tv/Community.kt`
- `apps/tv/src/test/kotlin/os/yaai/tv/ThumbnailTest.kt`

- `apps/tv/src/main/res/layout/comment_row.xml`
- `apps/tv/src/main/res/drawable/comment_focus.xml`
- `apps/tv/src/main/res/drawable/comment_vote.xml`

- `apps/tv/src/main/kotlin/os/yaai/tv/ChannelPage.kt`
- `apps/tv/src/androidTest/kotlin/os/yaai/tv/DetailsCheck.kt`
- `apps/tv/src/androidTest/kotlin/os/yaai/tv/BrowseCheck.kt`
- `apps/tv/src/main/kotlin/os/yaai/tv/CollectionSidebar.kt`
- `apps/tv/src/main/kotlin/os/yaai/tv/HomeActivity.kt`
- `apps/tv/src/debug/kotlin/os/yaai/tv/VisionGallery.kt`

- `apps/tv/src/youtube.rs`

- `packages/ui-gpui/src/youtube.rs`
- `packages/ui-gpui/src/youtube/home.rs`
- `packages/ui-gpui/src/youtube/protocol.rs`
- `packages/ui-gpui/src/youtube/state.rs`
