---
description: Connect profile-owned media servers to TV browsing and native playback.
tags: [specs, sources, tv]
---

# TV library worker

One background worker owns the active profile's library sessions and [[specs/profile-store.spec]] connection.
The Android surface supplies immutable actions, never endpoints for playback.

## Rules

Carry the audio track kind on library rows for both sources. Do not infer track identity from display copy or artwork.

### Sessions

For Connected services return only the presence of the active viewer’s Plex and Jellyfin grants and the matching YouTube and Twitch client grants. Keep credentials on the worker. Report a storage failure separately from absence.

List picker rows with only `id`, `name`, `avatar` and `primary_color` in creation order. If saved preferences are invalid, return null for both appearance fields on that row and still reject selection. Accept `rename` only for the active owner. Validate `term` under [[specs/profile-store.spec#Device storage]] and return `renamed` with the trimmed `name` after saving. Keep the current session and all other profile data intact.

Return the active viewer’s validated preferences with selection. Save a whole replacement only for the current owner on the library worker. On storage failure keep the prior settings and let the viewer retry.

- Create one server session per provider and active profile, plus the spare sessions of [[specs/tv-prefetch.spec#Library worker]]. Drop the active ones when switching, away from the library worker's thread. Never reuse a challenge, cursor, artwork or token from a previous session.
- Restore only the selected profile's grant. An absent grant offers connection. Start Plex PIN or Jellyfin Quick Connect only on explicit request. Keep the challenge on the worker and deliver its display code only to the pairing surface. Never include it in diagnostics or captures. Handle pending, expiry, denial, cancellation and retry.
- Recheck the pending screen generation after provider approval and before saving. Discard a late approval if Back, Home or viewer selection has invalidated the request.
- Persist an issued grant before entering the library. Retain it on the worker if storage fails and retry the save before asking for another grant. Forget removes only this provider from this profile.
- Use [[specs/plex-source.spec]] for server choice and [[specs/jellyfin-source.spec]] for explicit server configuration. Keep the device identifier stable per profile.

### Discovery

For default Home, accept `mixed` and resolve each connected provider’s first Continue watching and Recently added pages under one generation. Use the same provider’s recently watched episodes and resume list as evidence for suggestions. Keep successful shelves when another read fails, but stop on denied access. Do not infer a first watch.

Return `shelf` on each mixed row. Keep `resume` playable in provider order. In `recent`, keep movies and group named episodes by exact show title and validated series ID within the source. Keep episodes without a validated series ID in a separate local folder with that title. Use the same distinction when matching history for suggestions. Open a verified Home show through the provider’s complete numbered episode listing. Without a series handle retain a local folder of recent episodes in season and episode order. Keep unnamed episodes individually playable. In `for_you`, use recently added episodes of those viewers’ shows, excluding exact resumed or recently watched keys. Group verified suggestions once per series and keep unidentified suggestions playable. Use the validated series backdrop and poster for grouped shows, omitting episode stills and summaries. Omit empty shelves. Deduplicate across visible mixed shelves before publishing, prioritizing Continue watching, Recently added and then suggestions. Retain original provider offsets and matched playback choices. Compare verified series handles within each server, exact local items and unambiguous cross-server evidence under [[specs/identity.spec]]. Never discard a title because another shelf is hidden. Artwork, queue and open use the provider’s original combined index, even when a shelf is absent on one server. A folder cannot be queued.

The active viewer can open Continue watching, Recently added, Recently watched or Music on either server. Keep the collection kind with its pagination state. A Home request specifies Continue watching, Recently added, Recently watched or Music for both servers, independently returning each first page under a fresh generation. Reuse the search identity and source rules, but never write collection names into search history. After reconciliation on Home, place Jellyfin-only rows preceding a shared title before it while retaining Plex order. Keep the already presented lead stable across partial updates. A changed category invalidates previous row indices. A library request can page through the same collection without switching the query on More.

Home library shortcuts use a SHA-256 digest of a domain tag, the profile’s current queue source binding and the root library identifier. Expose only the provider and digest at the root. Before opening a saved, visible shortcut, reload the root under the current grant and require exactly one matching library. Never open a library by a stale offset, name or another profile’s binding. Hand off the chosen library to normal paged browsing. A missing or ambiguous match is unavailable.

### Unified Library

Accept setWatched only for the current viewer, catalog generation and selected row. Resolve each matched server item inside the worker. Support movies, episodes and whole seasons. Acknowledge successful writes and report failures, including partial success. Reload provider data after writes.

- Use `catalog` with an empty term to refresh the current viewer's Library Home. Read the authenticated roots and mixed discovery shelves in the provider workers. Merge trimmed names case-insensitively in server order, Plex first and then additional Jellyfin names. Publish the list together when both reads settle. Include Collections if at least one server exposes a collection, preserving a configured category of that name. Keep a successful source usable independently.
- Resolve a selected name against these roots only. Use opaque, viewer-scoped paths for nested entries and an episode's validated server series. Expire paths when the viewer or grant changes. Never use episode text as a series key. Supply a synopsis of at most 2,048 characters when available. The same paths can open shows from Home and Search. Resolve the existing row normally for a recent folder with no series key.
- Use the generation, cancellation and exclusive loan rules of Search. Poll without waiting on a network read. A new generation supersedes outstanding work. Append one page per available source only for the current prior generation and exact route. Check cancellation before reading a continuation. If a continuation fails transiently, keep that source’s previously loaded rows and retry cursor alongside successful appends from other sources. Do not reuse rows after denied access. Reconcile the loaded set again, preserving source offsets for artwork, playback and queue actions. Never store a category or path in search history.
- Apply [[specs/identity.spec]] to titles. Within an already matched show, join unambiguous equal season numbers and retain each provider's folder handle. Within Collections join unambiguous same-named groups. Prefer a source with a valid saved resume point, then greater known picture height, then known duration, then original source order. Leave every equivalent source selectable. Never guess technical quality from display names or probe playback while browsing.
- On `cancelCatalog` retire only the matching generation. Each bounded blocking read may finish. Check cancellation before starting another shelf or probe and suppress stale completions.
- On Library Home a recent folder represents a grouping label, not a playable identity. Join only unambiguous same-named groups with validated series handles. Reconcile the playable children independently.
- For a unique pair of verified show folders across servers, allow one label to append a parenthesized four-digit year. Keep conflicting years and ambiguous pairings separate. This display rule never establishes a playable match.

### Browse

Expose the Plex library kind on section rows only. Group unknown and photo sections under a generic library symbol. Never infer the section from its name.

Return display details with the visible card request even without an image. Keep only plain text synopsis (up to 2,048 Unicode scalars), running time, resume point and playability alongside the card. Never retain the transport plan on the card.

For visible cards, the artwork worker requests a short-lived image plan by viewer, source and row index. On Home and Search also require the current query generation. Resolve the image from the server item only. On Home allow a landscape still from an equivalent matched source on the same query without changing playback order or source selection. For the featured Home title, allow an optional logo from either matching movie or show source under the same authentication and cancellation rules. A logo remains eligible even without a cover or backdrop. Omit credentials entirely when there is no artwork. Use the primary Plex thumbnail first for episode stills, season covers and music. Carry the logical media kind separately from translated copy. In Library and Search prefer the primary image for both services. Search uses posters for films and shows and square covers for music. Mixed shelves can request the landscape alternative for a movie alongside episodes. On Home prefer landscape backgrounds for series and films. For Jellyfin movies and shows there try a tagged backdrop before the primary image. Fall back to the other image on the same item and server when unavailable, including a failed download or decode. Skip fallback after cancellation. The current library selection may also request the same item’s secondary image for a separate preview, using the identical origin and cancellation checks. Request original server art for the settled feature and bound the decoded result to the application display. Do not request a full-size image for every card. Prefix episode context with season and episode numbers when available. Use the same origin checks, byte limit and redirect policy as music sleeves. Keep credentials out of the row model. Release obsolete images on navigation.

For music supply artist, album and optional same-origin sleeve (including the parent album image when a track lacks its own) with the direct plan. Load the cover off the playback path with the source header, reject redirects and cap the encoded image at 4 MiB. Drop it on close.

For direct and queued library playback, return the provider’s release year as a decimal string in `releaseYear` and an authenticated same-origin logo plan in `artwork`. Return null independently for each missing field. Resolve both from the selected item, never from a queue label or another source. Load the logo off the playback path with the same checks as Home artwork.

- Root lists libraries. Provide continue watching, search, opening a library and descending through folders, shows, seasons, albums and tracks. Keep provider item handles and cursors on the worker. Append only the next page of the current list. Back restores the previous page and selected row. Return the entered folder name on each page. Include the series for a season and the artist for an album when known from the item or its parent. Limit each component to 128 Unicode scalars and collapse whitespace. Derive headings from the worker stack so Back and pagination keep the correct context.
- A playable selection prepares a direct stream at its resume position. Only the player bridge may consume the URL and authorization header. Never retain them in presentation data, saved state or logs. Report actual playback progress for the active title only.
- Never use a failed provider to clear another provider's state. Errors retain the last successfully loaded collection for retry.

### Search

Run at most one search per server at a time. The library worker lends the session exclusively to its provider task until completion. Replace queued queries with the newest. The active viewer owns the result receivers. Each successful top-level search or Home refresh replaces the previous combined results without stacking old lists. Drop stale pages before publishing. Use fresh worker-local database connections and retain provider keys inside Rust. Reconcile complete and partial result sets with [[specs/identity.spec]]. Resolve an activation against the current query, provider and original row only. Opening a folder replaces provider rows. Retire both the query and the changed provider’s index mapping before returning the folder, even when the caller has cancelled.

### Queue

For Shuffle, read every page of the chosen catalog folder and its descendants on the provider workers. Check cancellation before each read. Visit each server item once and reconcile copies before choosing a random order. Bind that order to the current catalog generation. Leave the saved queue untouched. On mixed Home without a folder, use the available playable rows.

For direct video playback return the first available queue occurrence to a head request without selecting it. Also read session-bound neighbors. Keep the original next key on the worker across queued playback, bound to that viewer, server grant and original session. Resolve it once on return. Return previous and next availability only. An explicit step resolves the requested neighbor to a fresh playback plan. Follow numbered episodes across seasons or authenticated movie collection order, verify membership and stop at boundaries without wrapping. Never use unrelated recommendations. Preserve the existing manual sibling shelf. Include the first available occurrence matching the playing source and item, if any. Verify the active library session before matching a server title. Exclude that match from Next until it leaves the queue. After Next or failure reaches a boundary, report the first other playable occurrence, if any.

During library playback allow a read-only season or album lookup on the active source. Require a matching viewer and playback session. Keep at most twelve other items of the same kind from the verified parent, starting after the current item and wrapping once. Keep keys private to the worker. Resolve artwork and activation only by a position in that session’s list. Activation uses fresh direct playback resolution without changing the queue or browse stack. Ignore stale and out-of-bounds selections.

Resolve a playable row against the current account and collection. Store only opaque source and title identifiers in [[specs/queue.spec]], keeping display labels separately in [[specs/profile-store.spec]]. Bind saved references to the original server and viewer. Recheck the connection before resolving fresh metadata by item key. Never reopen by a row position after leaving the collection. Keep the browse stack unchanged during queued playback. Scope public YouTube IDs to each viewer. Derive previous and next availability from the ordered snapshot, ignoring failed entries. When a provider is still lending its session to search, keep the occurrence available. Collect finished jobs without blocking. While busy, retry resolution only for that viewer’s still-selected occurrence without repeating the original queue edit.

For a visible queue thumbnail, request `queue` with verb `artwork`, active owner and exact occurrence ID. Recheck the saved source binding as for playback. Look up the provider key in that owner's snapshot even for repeated titles. Ignore display labels and row positions. Never select an entry, restore a connection, alter the browse stack, prepare playback or write the queue for artwork.

Use the connected server's existing artwork for that key when available. Otherwise request the same server's `/library/metadata/{key}/thumb` and fall back to its same-key art for a validated Plex rating key or `Items/{id}/Images/Primary` under the Jellyfin server prefix for a validated item ID. Only the image loader receives the temporary authenticated plan. For public YouTube video IDs return the validated `https://i.ytimg.com/vi/{id}/hqdefault.jpg` address without credentials. Network reads belong on the artwork worker. Missing, borrowed or changed sessions leave the label usable without a thumbnail.

### Playback identity

For direct, queued and sibling playback derive an opaque fingerprint from the viewer's current source binding and the validated show ID across seasons or a single unambiguous film collection ID. Keep shows, collections and individual titles in separate namespaces. Fall back to the item's own ID when a group is unavailable. Never group by title, season, path or browse position.

### Timeline

Send Plex or Jellyfin the observed media clock only after playback starts. Use one new session ID per open, report playing every ten seconds plus pause, resume and stop, and reject a changed owner, different provider or stale session. Never infer watched time from read-ahead. Keep network writes off the video and input threads.

### External subtitles

Send external text tracks with the original movie or episode plan, separate from the embedded stream list. Use only validated [[specs/plex-source.spec#Direct playback]] stream paths for Plex or generated [[specs/jellyfin-source.spec#Direct playback]] text addresses for Jellyfin. Pass a label, language, forced and hearing-impaired flags where supplied, and decoder format with each address. Keep the address in the playback host only. Offer SubRip, WebVTT, SSA/ASS and TTML files. Reuse that inventory for the same source across delivery changes. A sidecar must never require video conversion or change a server selection.

### Direct versions

Resolve all eligible versions on video open from a single provider response, including queued items. Start the first. Keep alternate endpoints, sidecars and Jellyfin report handles inside the current viewer’s library worker. Offer only compact technical metadata (height, codec, range and audio languages when known) and the ordinal. Do not derive labels from file paths. Match the active session and require the original transport before changing files. On Jellyfin, close the old timeline and bind progress to the selected source. Do not run default-file conversion against a different version. For missing audio on an alternate file, allow audio conversion with copied video only on the exact active source. For Plex bind the decision to the selected part. Stop that job and restore direct transport before rebinding another file. Retire choices on stop, replacement or viewer change.

### Plex video compatibility

For the active Plex video only, use the same player controls and exact viewer and playback session checks as Jellyfin. Resolve an alternate against the original rating key on the same authenticated machine. A new server job gets a separate UUID and a checked decision from [[specs/plex-source.spec#Server alternatives]]. Report progress with the server job identifier during HLS. Stop the previous job on replacement, cancellation, profile change, disconnect and end. A rejected decision may advance automatic compatibility recovery. Other errors stop automatic retries. Never change the server’s subtitle or audio selection.

### Jellyfin video compatibility

For an alternate stream, pass the active original’s text track labels and separate authenticated ASS or WebVTT addresses to the playback host. A missing subtitle must never prevent playback.

Keep direct playback first. If video or an expected audio track is missing at startup, treat that delivery as incompatible. Hide an incompatible remux for the rest of this playback session, including after rollback. Permit a delivery change only for the active viewer, Jellyfin video and exact open session. Resolve the source from the worker’s original unbound timeline, never from a row number or a URL sent by the interface. Keep the host session stable. Give each HLS attempt a fresh server session and report that session’s delivery. Map a selected audio ordinal only when the player and original source agree on track count. For MPEG-TS, skip remux if the selected original audio codec is not supported by the extractor. Cancel the previous job on replacement, profile changes, disconnect and on stop, including cancellation before a first clock report. Do not invent viewing progress for cancelled starts. Switching back to the original restores direct reporting. Never request subtitle burn-in. See [[specs/android-video.spec#Transport]].

### Lyrics

Only the current music session can request lyrics. Read timed lines from the selected Plex track or lines and available word spans from Jellyfin. Never borrow lyrics from another source or guess missing word times. Resolve its identity on the worker. Fetch on explicit request and keep the parsed timeline on that worker until stop or replacement. Use the clock and word spans from [[specs/player.spec#Timed lyrics]]. Convert byte ranges to UTF-16 only at the Android boundary. Never store text or endpoint data in logs. A missing or failed lyric request leaves playback untouched.

Send the current timed occurrence and its neighboring phrases from the same clock lookup. Exclude starts at or beyond the known recording end. Supply the upcoming phrase before the first cue and preserve timed blanks in the center.

## Covers

- `apps/tv/src/library.rs`
- `apps/tv/src/library/`
