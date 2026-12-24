---
description: YouTube account adapter using Google device authorization, the YouTube Data API and the account's authorized TV endpoints.
tags: [specs, sources]
---

# YouTube source

The adapter reads and changes the signed-in household account for [[screens/youtube-home.screen]]: Home, liked videos, History, Watch later and Trending pages, ratings, Watch later membership, comments and playback history. It returns metadata and an external watch URL, for explicitly configured collections. SmartTube is the implementation reference ([[adr/0021-service-stream-references.adr]]).

## Rules

### Device authorization

- Public release builds must exclude the household registration even on the signing machine. Fail assembly if the release APK contains `assets/tv-client.json`.
- At activity startup on first account use, accept a private TV registration supplied by the device administrator through Android managed configuration. Read `youtubeClientId` and `youtubeClientSecret` together. Reject partial, blank, whitespace-bearing or oversized values without falling back. Only absent policy permits the private build asset (`assets/tv-client.json`).
- When both managed policy and the private build asset are absent (the default in release and standard debug builds), check first whether the active profile already holds a saved refresh grant in `profile_youtube` for a persisted `youtube_client` row (`'tv'` if not rejected in this process, otherwise `'custom'`) so a viewer signed in with the fallback client is never signed out when YouTube TV discovery later recovers. When no grant exists yet (unless the viewer just submitted a custom client via phone paste), follow SmartTube's main path first: retrieve YouTube TV's OAuth client identifier and secret at runtime from YouTube's TV web app (`https://www.youtube.com/tv`) and its `base-js` / `m=base` script (falling back to the legacy `m=main` path), following SmartTube's MediaServiceCore `AppInfo`, `AppServiceCoreCached` and `ClientData` extraction. Persist the discovered `(client_id, client_secret, script_url)` in the local owner-only SQLite `youtube_client` table (`kind = 'tv'`, [[specs/profile-store.spec#YouTube OAuth clients]]) and cache it in memory for up to ten hours. When `/tv` returns the same `script_url` already saved in SQLite, reuse the persisted pair without redownloading the script. Keep the last valid cached or persisted TV pair if a refresh fails; never cache cold failures. On a client-credential rejection during an OAuth exchange with discovered credentials, record the rejected pair for this process, invalidate the cache and retry discovery at most once. If re-discovery returns the identical rejected pair, fails with a non-transient error, or the retried OAuth exchange is rejected again, clear the stale `'tv'` SQLite row and fall back to a saved `'custom'` client or the phone setup. Treat transport failures and HTTP 408, 429 and 5xx as transient outages: return a retryable failure and preserve the saved `'tv'` row instead of opening Google Cloud setup.
- Fallback when YouTube TV credentials cannot be retrieved or remain rejected after re-discovery: use a user-supplied Google Cloud OAuth client saved in local SQLite (`kind = 'custom'`). When none is saved yet, lead the user on TV to create a **TVs and Limited Input devices** OAuth client in Google Cloud Console and paste its Client ID and Client Secret from their phone through the local encrypted QR handoff ([[screens/service-pairing.screen#Data]]), persist it as `kind = 'custom'` in SQLite, and continue directly into Google device sign-in using that saved client. If Google rejects a saved `'custom'` client, remove it and re-open the phone setup with a rejection notice. On explicit disconnect, remove the viewer's YouTube grants for every stored YouTube client. Settings connection status checks the viewer's persisted grants against cached and stored YouTube clients without blocking on network discovery.
- On desktop, explicit `YAAI_YOUTUBE_CLIENT_ID` and `YAAI_YOUTUBE_CLIENT_SECRET` take precedence; partial configuration fails closed, and absent configuration follows the same runtime YouTube TV discovery with SQLite `youtube_client` persistence (`[[specs/device-store.spec#Authorization]]`).
- Validate the extracted script URL against HTTPS `www.youtube.com` under `/s/` without redirects, credentials, explicit ports or path traversal. Use the first matching Google OAuth client pair from the script. Never commit credentials to version control (`BP-SEC-001`) or expose them in logs. Use the same resolved client for Settings connection status and account operations.
- After an unauthorized response refresh at most once and replay only known reads. Include comment and reply pages and outstanding playlist or Watch later confirmation reads. Preserve the confirmation target across token renewal. Never replay the edit, rating, vote, history update or subscription change.
- Use the active Google TV and Limited Input registration directly for code requests, polling and token refresh. Private builds may package a household registration under [[adr/0023-private-tv-registration.adr]]. Never log credentials or codes. No household exchange, document import or device enrollment is required.
- Request only the YouTube account scope, which rating, Watch later and history writes need. Return the provider's user code, verification URL, polling interval and expiration; perform one HTTP request per poll with caller-owned cancellation and scheduling. Distinguish pending, slow down, denied and expired from authorization success and request failure.
- Persist refresh credentials through the device store ([[specs/device-store.spec]]). Keep short-lived access tokens on the worker only. Refresh with the provider on restore and when requested; retain the previous refresh token if the response omits a replacement. Distinguish revoked grants from transient provider failures. When Google reports a grant without the requested account scope, require fresh sign-in.

### Liked videos

For a selected brand channel follow [[specs/youtube-source.spec#Channel selection]]. The following Data API contract applies to the owner.

- Use authorized `videos.list` with `myRating=like` and `part=snippet`. Return the provider's order, video identifiers, titles, optional thumbnails and pagination token. Build an external watch URL from a validated identifier.

### Transport

On Android, cancel superseded collection reads while awaiting headers or body bytes. Limit cancellation to reads on the requesting worker. Leave credential exchange, account writes and playback reporting independent.

- Use HTTPS with certificate validation, no redirects and bounded request duration and body. Reject HTTP and malformed response failures without printing provider payloads or credentials. Report a rejected authorization as unauthorized so the caller can refresh once.
- On Android ARMv7, use the blocking native TLS client with vendored OpenSSL and Android system trust roots. Verify the server certificate and hostname. Keep desktop curl. Both transports preserve OAuth form encoding, JSON requests, TV user agent, provider status and response media type.
- Keep the paired exchange separate. Use the existing OpenSSL and Hyper stack with a dedicated trust store and asynchronous TLS through tokio-openssl as specified in [[specs/television-oauth.spec]].
- Send the bearer token only to `www.googleapis.com`, `www.youtube.com` and `s.youtube.com`.
- Load optional JPEG video thumbnails from approved YouTube image hosts and video-thumbnail paths. Accept channel branding from HTTPS yt3.googleusercontent.com and yt3.ggpht.com only. Never send authorization headers or follow redirects for images. Limit the request duration and downloaded body. Treat absent, rejected and unavailable artwork as the same fallback.

### Channel selection

On Android TV request `account/accounts_list` with owner and brand accounts, without personas. Read enabled channel names, handles and page IDs only from direct account items in the first account section. Treat the selected owner without a page token as the default. Never expose page tokens to the UI. Bind each choice to the latest list for this viewer. After sign-in and on the first Home read without a saved choice, offer the picker in [[screens/youtube-channel-picker.screen]]. Settings can request it again.

Persist the selection per grant under [[specs/profile-store.spec#Provider grants]]. Restore before the first read, preserve through renewal and discard account caches, cursors and playback state on change. As in MediaServiceCore YouTubeSignInService, send the selected numeric `X-Goog-Pageid` with authenticated YouTube TV requests including player, playback and watch time. Omit it for the owner, account enumeration, OAuth and public requests. Use the signed TV `VLLL` list for a brand channel’s likes to avoid reading the owner’s likes.

### Authorized TV endpoints

- Call `https://www.youtube.com/youtubei/v1/` endpoints with the bearer token and a pinned TV client name, version and user agent. Configure no API key or client credential for them.
- Accept a video identifier only when it is non-empty and uses letters, digits, `-` or `_`. Reject anything else before a request.

### Collections

On mixed Home share displayed video IDs across discovery and Watch later, including continuations. Preserve the first occurrence. Keep standalone Watch later independent.

- Lives uses the authenticated TV `FEtopics_live` browse target from MediaServiceCore’s `BrowseApiHelper.getLiveQuery`. Use the same ordered shelves, direct video tiles, duplicate suppression and independent continuations as Home. Keep the provider’s live badges authoritative.

- Home browses the authenticated TV target `default` used by SmartTube. Keep ordinary shelves in order with their supplied labels. Preserve the first playable occurrence of each exact video ID across Home pages. Ignore promotional shelves and nested actions. Flat consumers follow only the feed continuation.
- On TV keep separate continuations for the vertical feed, each horizontal list (action 36 by row) and the viewer's Watch later context row (39 starts it, 40 continues it). Load as focus approaches the end. Return stable account indices even when a row grows in the middle. Never send the cursors to the UI. Reset them on feed replacement. Watch later membership is independent of Home discovery.
- On TV, account action 56 fills the running time shelves of [[screens/youtube-home.screen#TV collections]] after the first Home page. Read up to three additional pages of signed-in Home recommendations. Follow the vertical continuation first, then use any remaining requests for shelf continuations in display order. Leave the Home, row and Watch later cursors unchanged. Never substitute subscription uploads or trending videos. Read the running time from the tile’s display clock (`m:ss` or `h:mm:ss`). Skip live tiles, tiles without a valid clock and video IDs already shown on this Home, and record the rest as shown. Label each tile `short` (at most 15:00), `medium` (above 15:00 and under 48:00) or `long` (48:00 and above) and return short tiles first, then medium, then long, each in feed order, with stable account indices. Keep no cursor for these shelves.
- History browses `FEhistory`, Watch later browses `FEmy_youtube` with the Watch later parameter and Trending browses `FEtrending` with its explore parameter. Load a page only on request. If the first Trending page is empty or its browse target is missing, show the Data API mostPopular chart. Treat HTTP 400 on the initial Trending browse as a rejected browse target and use the same chart fallback. Keep chart continuations on the Data API.
- The next page sends the previous page's opaque continuation. A page without one is the last.
- Return the provider's order. Keep only video tiles with a valid identifier and title; drop channels, playlists, shelves and promotions.

### Video tile labels

For a compact recording line, read the channel, whitespace, play-arrow icon and accessible numeric views, optionally followed by whitespace and an accessible numeric upload age. Keep the existing two-line layout. Read both directly from the signed browse response before requesting missing details.

- Return optional channel, views, publication and duration labels from the same playable TV tile. Leave them absent in the initial Data API results. Keep the video when labels are missing or ambiguous.
- A `lockupViewModel` entry carries the same labels in its own rows. Read the channel from a first metadata row of exactly one part. Read the single thumbnail badge: the live style marks a broadcast, the default style with a valid clock gives the duration. On a broadcast, read the audience from a second row of one numeric part. On a recording, read views then publication from a second row of exactly two numeric parts. Any other shape leaves those labels absent. Ignore row badges. Mark an accepted music entry as music.
- For a visible TV recording missing a channel or upload age, the TV worker may fill gaps one at a time using a read-only signed `next` call (action 46). Allow the same fallback for the current recording missing playback labels. Match the requested video and primary owner. Read only the owner title, relative `dateText` and recording view count, ignoring live counts, absolute dates, suggestions, tracking and account controls. Never report play or change history. Discard stale results on viewer or feed changes.
- Preserve Unicode and provider formatting. Trim surrounding whitespace and reject blank labels, control characters, direction overrides and labels over 256 UTF-8 bytes. Ignore badges, menus and accessibility prose.

### Search and subscriptions

- Use the signed-in TV client for both reads. Send a trimmed nonblank `query` to `search` or `browseId` of `FEsubscriptions` to `browse`. Subsequent calls send only the opaque continuation and client context to the same endpoint. Reject blank terms and blank cursors before sending.
- Search reads the first result shelf's horizontal list and its own continuation. Skip one leading TV filter cluster when present. Never search past an empty or unknown first result row. Exclude later shelves, including recommendations and related searches. Continue through the horizontal list, grid or first shelf of a section continuation returned by the search endpoint.
- Accept direct video tiles and direct `lockupViewModel` video entries only. For the latter require a title and matching content and tap target identifiers. In search also accept music entries with the same direct video watch action. Accept direct channel tiles and `lockupViewModel` channel entries when the canonical channel ID matches the primary browse action. Keep channels separate from playable indices. Selection (action 47) opens the [[specs/youtube-source.spec#Channel page]] for a channel in the current search. Leave the search batch and cursor intact.
- Subscriptions reads the account's `FEsubscriptions` tab or its direct TV surface. Accept a standalone upload grid or untitled upload shelves of up to three items each. Ignore mixed-layout recommendation grids, titled shelves, long shelves and other tabs. Continue through the section list or grid using only the list's own token.
- Keep playable video tiles with valid identifiers and titles in source order. Ignore ads, promotions, Shorts, subscription feed channels, nested menu actions and their cursors. Preserve empty lists, reject unrecognized roots and propagate request failures. Never substitute another feed.

### Watch later membership

- Read membership from the account's add-to-playlist options for the video: the Watch later option's selected state.
- Add with `ACTION_ADD_VIDEO` and remove with `ACTION_REMOVE_VIDEO_BY_VIDEO_ID` on playlist `WL`. Report success only for a successful provider response; the caller keeps the previous confirmed state on failure.

### More videos from this channel

- On explicit player demand, account action 35 takes the playing video ID with index -1. Read the primary owner as in playlist and channel controls, then issue one signed TV `browse` for that channel's Videos tab (`EgZ2aWRlb3PyBgQKAjoA`). Use the same account for both reads.
- Follow MediaServiceCore's TV Videos shelf marker (`EgZ2aWRlb3MYAyAAcA` prefix) and require the shelf endpoint to name the confirmed channel. Accept only direct video tiles from that shelf. Skip conflicting targets, promotions, the playing video and duplicates. Keep provider order and stop at 12. Never follow cursors, search, or use another shelf as a fallback.
- Return the validated video ID for explicit activation, title, owner name and available tile artwork and duration. Keep results local to the request. Leave feed order, cursor, pending actions, queue and history unchanged. Discard late responses after a viewer, playback or panel change. Empty or unavailable results supply no choices.

### Channel page

- Action 29 retains the verified subscription target. Read the matching channel’s signed TV header and Videos shelf in default newest-first order. Keep the primary channel controls and signed owner avatar available if either optional read fails. Validate image origins and exact channel identity before exposing artwork. Use the TV background for the full backdrop and its centre strip for the banner. Fall back to channels.list for missing branding.
- Highlight the newest upload and recommend other videos from the same verified owner, preferring the channel's own additional shelves. Never import another channel's tiles, ads, autoplay or a generic recommendation feed. Continue the Videos shelf with action 38 for the same target only. Changing subscription must preserve this cursor. Keep the player's separate action 35 bounded.
- From Search use the exact selected channel ID. Offer subscription controls only when primary watch metadata for an upload confirms the same owner. Keep the page available without that confirmation. Propagate a failed Search browse for account renewal or error feedback and leave Search intact.
- Read direct playlist tiles from the selected channel’s signed TV Playlists shelf. Require the playlist ID to match its VL browse target. Open each playlist on demand with signed TV browse (action 57). Keep IDs and cursors on the worker. Check channel, playlist and video ownership. Skip unavailable entries and duplicates within each row. Load a preview of up to 50 videos per playlist in provider order. Continue through playlist pages on demand. An unavailable playlist leaves the other shelves intact.

### Playlist and channel controls

- Read the signed account's playlist picker for one video from `playlist/get_add_to_playlist`. Preserve provider order, including Watch later. Require unique playlist IDs, nonblank names and explicit `ALL` or `NONE` membership. Reject conflicting video or playlist targets in the edit endpoints. Ignore unrelated controls.
- Send the selected playlist and video to `browse/edit_playlist` with the same add and remove actions as Watch later.
- For audience refresh (action 44), match the playing video and primary owner in signed TV `next`. Read only a numeric label from `videoViewCountRenderer.viewCount` when `isLive` is true. Subscription controls are optional. Ignore recording totals and unavailable updates.
- Read the active video's channel from the signed `next` response. Match the current video and any metadata video ID. Use only the primary watch metadata and its owner, including a separate owner section. Require a channel name, a single consistent channel ID and explicit subscription state. Return available publication and view labels from that metadata. Ignore autoplay, suggestions and other owners outside the primary results.
- Subscribe or unsubscribe through `subscription/subscribe` or `subscription/unsubscribe` with that channel ID and empty notification parameters. Never forward opaque commands or expose them in diagnostics.
- Each operation targets the video and playlist or channel from the original read. Reject provider errors. After a write, read again with the same account and video. Return fresh results only when the same target confirms the requested state. Treat missing, ambiguous and unchanged results after a requested change as failures. Distinguish unchanged membership after an accepted playlist edit so the caller can retry only the read. Never repeat the edit to obtain confirmation.

### Ratings

- Read the rating from the video's watch-next `likeStatus`: `LIKE`, `DISLIKE` or `INDIFFERENT`; an absent or unknown status is none.
- Set Like with `like/like` and Dislike with `like/dislike`. Clear with `like/removelike` or `like/removedislike` according to the previous confirmed rating; clearing a video with no rating sends nothing.

### Comments

- Find the top-comments continuation in the video's comments engagement panel (`panelIdentifier` or `identifier.tag` equal to `comment-item-section`), checking the panel's sort menu before panel content continuations. A video without that panel has disabled comments, distinct from a failed request or an error-bearing response.
- Read top-level comment pages and reply pages from validated provider continuation roots (`itemSectionContinuation`, `commentRepliesContinuation`, or `onResponseReceivedEndpoints` / `onResponseReceivedActions` body items). Support both classic `commentRenderer` and modern `commentViewModel` with `frameworkUpdates.entityBatchUpdate` payloads. Reject blank cursors before sending and reject unrecognized or error-bearing roots.
- Each page returns comment identifiers, authors, text, optional published labels, reported liked state, optional reply cursor and provider-issued vote capability on comments and replies in provider order, plus only that list's own continuation for the next page. Keep inline replies, active TV detail parent comments and nested comment tokens out of parent and reply lists, and keep opaque continuation and action tokens out of `Debug`.
- Preserve Unicode emoji and accessible custom emoji labels in the text of comments and replies, including emoji-only messages. For inline artwork return optional text and image runs only when a native YouTube image is available. Accept classic emoji thumbnails and modern image attachments with valid UTF-16 ranges. Keep all other text intact. Accept at most 64 inline images per message from the same public image hosts as live chat.
- Support comment and reply like and unlike exclusively through provider-issued `performCommentActionEndpoint` tokens sent to `comment/perform_comment_action` — directly when present on the comment or its toolbar surface, or resolved once from the comment's TV `detailViewEndpoint` continuation after verifying the active comment identifier matches. Reject disabled or unsupported vote states without sending a mutation, and confirm `STATUS_SUCCEEDED` in `actionResults` before reporting success.

### Live chat

Preserve Unicode and custom emoji even in emoji-only messages. Prefer a Unicode character, then a nonblank shortcut or accessibility label over an opaque id. In addition to the public thumbnail hosts, allow only versioned emoji PNGs on the HTTPS www.youtube.com/s/gaming/emoji/ path for live emoji. Keep ordinary text and emoji in provider order.

Identify the TV watch screen and its app capabilities when requesting the conversation bar. Use the same full-animation TV watch context for discovery and polling, matching MediaServiceCore’s WatchNextService suggestions and LiveChatApiParams. Read the first usable reload continuation from that bar and the first usable timed or invalidation continuation from each chat page. Ignore blank and unrelated entries.

On explicit request resolve the selected video's live chat continuation from TV watch next. Read the live chat endpoint with the supplied continuation only. Return bounded text, author, message identity and provider polling interval. On discovery also return the public channel ID when the primary watch owner matches this broadcast. Ignore suggested owners. Missing owner metadata must never block chat. Preserve native emoji runs and author badge descriptions with their optional public YouTube images. Keep text fallbacks for accessibility. Keep the opaque continuation on the account, bound to this video. End when the continuation disappears. Never log chat or continuations.

### Remove from watch history

- Android action 45 accepts one video ID after explicit confirmation. On the account worker, look up that ID only in the signed TV History grid (`FEhistory`). Start on the selected History page when known. Otherwise follow at most twelve pages and reject a repeated continuation. Stop without editing when the target is missing, ambiguous or inconsistent.
- Follow SmartTube's single-item feedback request. Request English for this private menu lookup so the History removal label is stable when the icon is generic. Keep displayed collections in the viewer's locale. Select only the matching tile's remove-from-history menu command. Never forward a suggestion dismissal, playlist edit, arbitrary provider command or bulk deletion. Keep opaque tokens on the worker. Send exactly one token to the signed `feedback` endpoint once and require a processed response. Never replay the edit on authorization or transport failure.

### Playback history

- Start tracking by reading the video's playback tracking URLs from the TV player endpoint. Accept only `https://www.youtube.com` or `https://s.youtube.com` URLs under `/api/stats/playback` and `/api/stats/watchtime`. Create a fresh client playback nonce per session.
- Use one signed TV player read for both tracking and [[specs/tv-streams.spec#Public recording request]], on explicit Play or earlier when focus prepares the recording under [[specs/tv-prefetch.spec#YouTube worker]]. Play reuses a prepared read for the same video. Validate these independently on the account worker. Keep the same session and resume point across startup retries. Read playbackStartConfig.startSeconds only for the exact recording and below its declared duration. Do not infer resume from a thumbnail percentage. After 5.5 seconds without an account reply, allow public resolution to proceed and ignore late resume results. Reading metadata alone must never create a watch record. Use the history client TVHTML5 5.20260901, Cobalt 4 and its player signature timestamp (20802 for playback, 20795 for a separate history-only read). The general browse client can return UNPLAYABLE without tracking. Anonymous tracking can return success without updating the signed viewer. Require OK, an exact video ID, no ads and matching docid on both approved tracking addresses. For these Android reports use the authenticated www.youtube.com statistics routes, copying only ei, vm and of from the validated response with namespace yt. Pass only the tracking session to the account worker. Send account credentials only to the approved YouTube endpoints. Discard formats on history-only reads. Never send a bearer to media hosts or to the separate public recording resolver. If tracking fails, keep playback running.
- The first progress report creates the watch record; every report then updates watch time from the previous to the current position with the video length.
- Never return stream URLs in a history result.

### Accepted couplings

- MediaServiceCore V2 `Metadata` exposes generic `tileMetadataRenderer.lines[].lineRenderer.items[].lineItemRenderer` entries. Follow the July 2025 Home, February 2026 Subscriptions and January 2023 History layouts. Retain a sole channel text on the first line independently of missing or ambiguous details. Require a numeric `simpleText` with an accessibility label for views on the second. Allow leading badges and an optional `•` followed by a numeric publication label without a second accessibility marker. For a confirmed live tile only, accept a single numeric audience label in simple text or joined runs after any badge, without a publication date. Preserve provider wording and the channel even when the audience is unavailable. Never treat runs as recording views.
- MediaServiceCore V2 `Header` exposes `tileHeaderRenderer.thumbnailOverlays`. Accept a single `thumbnailOverlayTimeStatusRenderer` with style `DEFAULT` and a clock label (minutes and seconds, optionally hours). A single status with style `LIVE` identifies live presentation instead of duration. A single `thumbnailOverlayResumePlaybackRenderer.percentDurationWatched` integer from 0 to 100 may decorate a recording thumbnail. Ignore ambiguous overlays. Neither the percentage nor a display label may set playback position or length.

- The playlist picker follows MediaServiceCore's `addToPlaylistRenderer`. Channel controls follow its TV `singleColumnWatchNextResults`, `videoMetadataRenderer`, `videoOwnerRenderer` and `subscribeButtonRenderer` layout and SmartTube's channel-ID subscription actions.

- The TV client name `TVHTML5`, version and user agent are pinned from SmartTube's MediaServiceCore at `04c8dff`. A provider rejection of that client breaks every TV endpoint until the pin is updated.
- Runtime TV OAuth credential discovery mirrors MediaServiceCore's `AppApi`, `AppInfo`, `AppServiceCore` and `ClientData` at `04c8dff`: `GET https://www.youtube.com/tv` with the pinned TV user agent, extract the `base-js` / `m=base` script path (legacy fallback replacing `/dg=0/` with `/exm=base/ed=1/` and `/m=base` with `/m=main`), and read the first `clientId` and secret pair from that script.
- Search relies on the first results shelf identified by SmartTube's `SearchResultHelper`. The signed TV layout can prefix that shelf with a `clusterShelfRenderer` containing a clusters array and return `LOCKUP_CONTENT_TYPE_MUSIC` videos. Subscription upload rows follow `BrowseHelper` and the TV fixtures from August 2025 and February 2026, with a shorter final row allowed.
- Search `lockupViewModel` entries follow the signed TV responses captured in December 2026. Labels come from `metadata.lockupMetadataViewModel.metadata.contentMetadataViewModel.metadataRows[].metadataParts[].text.content`, the clock or live state from the single `thumbnailBottomOverlayViewModel.badges[].thumbnailBadgeViewModel.badgeStyle` (`THUMBNAIL_OVERLAY_BADGE_STYLE_DEFAULT` or `THUMBNAIL_OVERLAY_BADGE_STYLE_LIVE`) and artwork from `contentImage.thumbnailViewModel.image.sources`. Channels arrive as `TILE_CONTENT_TYPE_CHANNEL` tiles or `LOCKUP_CONTENT_TYPE_CHANNEL` entries whose tap command is a `browseEndpoint`.
- Browse identifiers and parameters (`FEhistory`, `FEmy_youtube` with `cAc%3D`, `FEtrending` with `6gQJRkVleHBsb3Jl`), the `tileRenderer`, `likeStatus`, `playlistAddToOptionRenderer`, `comment-item-section` and `commentRenderer` shapes, and the statistics query parameters follow the same reference.

### Community services

- Desktop and Android workers use optional DeArrow branding and SponsorBlock segment lookups for [[screens/youtube-home.screen]]. Only canonical eleven-character video IDs qualify. Send four lowercase hexadecimal digits of the SHA-256 digest for lookups and select the matching entry locally. Only the selected thumbnail request carries the ID and frame time. TV search uses the same segment lookup to learn whether a result carries a reported paid promotion, only while the viewer filters by it ([[screens/tv-search.screen#Filters]]).
- Allow credential-free HTTPS GETs to `sponsor.ajay.app` and `dearrow-thumb.ajay.app` only. Verify host and certificate, refuse redirects, user information and explicit ports, and stop on cancellation or after five seconds. Limit JSON to 1 MiB and images to 2 MiB. Keep the original artwork and title or continue without skips on failure.
- Use the first non-original locked or non-negatively rated submission for each replacement. Keep `>` until the TV formatter has protected the indicated words. Otherwise strip `>`, collapse whitespace and reject remaining control characters or empty titles. Accept only finite non-negative thumbnail times.
- Keep up to 64 intervals of at least one second in start order. On TV accept only `sponsor` and `selfpromo` with `skip` or `mute` actions. Treat an omitted action as a skip. Keep desktop limited to sponsor skips. Only skips enter the seek list. Once per playback session, seek to a segment’s end on confirmed position inside it with more than half a second remaining. Ignore duration differences over two seconds when both durations are known.

### Product boundary

- The signed-in YouTube Home feed is an explicitly configured source. Exclude unrelated suggestions outside it, related videos, advertising, inferred preferences or stream resolution.

## Covers

- `packages/youtube-source/src/tv/identities.rs`

- `apps/tv/build.gradle.kts`
- `apps/tv/src/main/kotlin/os/yaai/tv/YouTubeRegistration.kt`
- `apps/tv/src/main/kotlin/os/yaai/tv/YouTubePhoneSetup.kt`
- `apps/tv/src/main/assets/youtube-oauth.html`
- `apps/tv/src/main/kotlin/os/yaai/tv/HomeActivity.kt`
- `apps/tv/src/youtube/grants.rs`
- `apps/tv/src/library/bridge.rs`
- `apps/native/src/youtube.rs`
- `apps/tv/src/youtube_retry.rs`
- `apps/tv/src/youtube/community.rs`

- `packages/youtube-source/`
- `apps/tv/src/youtube.rs`
- `apps/tv/src/lengths.rs`
- `apps/tv/src/youtube/choices.rs`
- `apps/tv/src/youtube/home.rs`
- `apps/tv/src/youtube/chat.rs`
- `apps/tv/src/youtube/discussion.rs`

## References

- [Google OAuth for TV and limited-input devices](https://developers.google.com/identity/protocols/oauth2/limited-input-device)
- [YouTube Data API videos.list](https://developers.google.com/youtube/v3/docs/videos/list)
- [YouTube channel metadata](https://developers.google.com/youtube/v3/docs/channels)
- [SmartTube MediaServiceCore at 04c8dff: actions, browse, playlist, comments and tracking clients](https://github.com/yuliskov/MediaServiceCore/tree/04c8dff/youtubeapi/src/main/java/com/liskovsoft/youtubeapi)
