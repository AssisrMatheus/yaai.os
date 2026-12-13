---
description: Plex PIN sign-in, server choice, library pages, search, resume points, direct playback metadata and versions, timed lyrics and server video alternatives.
tags: [specs, sources]
---

# Plex source

The adapter reads the household's Plex account and one chosen Plex Media Server on a blocking worker, never the UI thread. The composition root supplies the client identity and persists tokens through the device store ([[specs/device-store.spec]]). Plex has its own protocol, separate from Jellyfin ([[architecture/sources]], [[research/media-sources]]). See [[architecture/layers]] and [[specs/player.spec]].

## Rules

### Identity

- Every request carries `X-Plex-Product`, `X-Plex-Version`, `X-Plex-Client-Identifier`, `X-Plex-Device-Name` and `X-Plex-Platform` headers and accepts JSON. Reject an identity field that is blank or holds anything other than visible ASCII and spaces before any request.

### PIN sign-in

- Create a PIN with `POST https://plex.tv/api/v2/pins`. Return its identifier, code, lifetime and the link page `https://plex.tv/link` where the person enters the code. The caller owns scheduling and cancellation; each poll is one request.
- Poll with `GET https://plex.tv/api/v2/pins/{id}`. A non-empty `authToken` is authorization. No token with remaining lifetime is pending. A missing PIN or an exhausted lifetime is expired.
- Return the account token as an opaque secret whose debug form is redacted, and keep the PIN identifier and code out of debug output. The caller persists it; the adapter keeps no copy outside the client that uses it.

### Server choice

- List servers with `GET https://clients.plex.tv/api/v2/resources` including HTTPS and relay connections. Keep resources that provide `server` and carry a machine identifier, name and access token.
- Keep only HTTPS connection URIs without user information, path, query or fragment. Order them local, then remote, then relay, keeping provider order within each group. Drop a server left without connections.
- Choose a connection by probing `GET {uri}/identity` with a 4 second limit. On concurrent transports probe up to six addresses together within one connection class, keeping the original priority when choosing among successes. When several local addresses compete, give HTTP connections 750 ms to establish within that four-second probe. If none verifies, retry that local batch with the normal deadline before leaving it. Never shorten a sole candidate, a remote or relay connection, or a catalogue request. Start catalogue requests as soon as the winner and all higher-priority outcomes are known. The client owns and joins outstanding lower-priority checks, which retain only probe inputs and expire on the same deadline. Finish local probes before trying remote and finish remote before relay. Never send a token during a probe. The first connection whose `machineIdentifier` equals the server's wins. Report no reachable connection when none answers as that server.

### Library pages

- Keep positive picture height from the first listed media version when supplied. An absent or malformed height is unknown.

- Discover collections through `/library/all?type=18`. Browse their members through `/library/collections/{key}/children` using the same verified server, numeric rating keys, paging and metadata checks as other folders.

- Retain an episode's valid `grandparentRatingKey` and a movie's sole numeric `Collection` tag ID for [[specs/tv-library.spec#Playback identity]]. Ignore ambiguous or malformed grouping metadata.

Keep the validated parent key for episodes and tracks only. Playback may read the first page of that season or album on demand, without mutating the browse stack. Missing or malformed parent identity yields no suggestions. Never substitute title matching.

- List `/library/sections` as libraries with key, title and kind: movie, show, artist or photo, and other for unknown types.
- Browse `/library/sections/{key}/all` and an item's `/library/metadata/{key}/children`, one page of up to 50 rows per call through the `X-Plex-Container-Start` and `X-Plex-Container-Size` headers. Advance by the raw number of rows received, including dropped rows. Stop on an empty page or on reaching `totalSize`. Reject a response whose `offset` differs from the requested start.
- Search with `GET /hubs/search` for a trimmed, nonblank query of at most 200 characters and a limit of 1 to 50 per hub. Flatten hub rows in order and drop rows Plex matched only through a related person or tag, marked by `reason`. Search returns one page. Retry an interrupted search or Continue watching read once on the same verified server after a short per-device delay. Never replay a timed-out query, an HTTP error, an oversized reply, a redirect or a malformed response.
- Read the user's resume list from `/hubs/continueWatching/items`.
- Request `includeGuids=1` on library pages, children, search and continue watching. For movies, shows and episodes, take external IDs only from the item's own `Guid[].id` entries. Recognise the schemes `imdb`, `tmdb` or `themoviedb`, and `tvdb` or `thetvdb` case-insensitively. Ignore unrelated namespaces, the primary Plex GUID and ancestor IDs.
- Preserve suffixes verbatim for [[specs/identity.spec]]. Keep identical repeats and mark conflicting values with an empty ID. Withhold all IDs on a malformed array or entry so the row stays separate.
- Preserve `editionTitle` including blanks and the optional inclusive episode `indexEnd` when supplied. A malformed edition or end prevents matching. Leave version absent because Plex media IDs and technical formats identify local playback options.
- For a movie or show use only a declared `Image` entry with type `clearLogo` whose URL names the same metadata key and clearLogo route, optionally followed by a numeric revision.
- Preserve source order, rating key, title, kind and available detail: year, summary, duration, resume position, watched state, parent and grandparent titles, indexes and artwork. Keep a rating key or library key only when it is decimal digits. Drop rows missing a valid key or nonblank title. Normalise zero or absent durations and offsets to absence. Keep artwork only as a `/library/` path on the chosen server. For a track without a usable thumbnail, try its album’s `parentThumb` under the same checks, then the album thumbnail path for a valid decimal `parentRatingKey`.

### Recent, watched and music

- Read one page from the chosen server's `/library/all` with `includeGuids=1` and the same paging headers, item mapping and error handling as [[specs/plex-source.spec#Library pages]]. Preserve the server's total and advance by raw rows even when every row is dropped.
- Recent requests movies and episodes (`type=1,4`) sorted by `addedAt:desc`. Watched requests the same types with `unwatched=0` sorted by `lastViewedAt:desc`. Keep only movies and episodes, requiring a positive view count for Watched.
- Music requests tracks (`type=10`) sorted by `addedAt:desc`. Keep only tracks and leave external IDs absent. All three lists use the rating key to open a selection and check direct playback then.

### Resume points

- At open, use the fresh metadata response’s positive `viewOffset` in milliseconds. An omitted or zero offset starts from the beginning, even when the earlier listing had a resume point. Do not issue a second request.

- Report playback with `GET /:/timeline` carrying rating key, metadata key, state (`playing`, `paused` or `stopped`), position and duration in milliseconds and a caller-supplied session identifier. Clamp the position to the duration, because Plex rejects a report past the end.

### Playback order

Home may request the same numbered episodes from a validated series handle without a current item. Playback still requires membership.

Read up to 64 pages of series allLeaves and sort by season and episode. Resolve a unique movie collection tag through type 18 and its index, then use the collection rating key and member order. Keep only an ordered set containing the current movie or episode. Fail closed on incomplete pagination.

### Watched state

- `set_watched(item, watched)` marks a movie, episode or whole season played or unplayed. Act only on those three kinds and reject any other before a request. Scrobble with `GET /:/scrobble` to mark watched and `GET /:/unscrobble` to clear it, carrying the item's decimal rating key as `key` and `identifier=com.plexapp.plugins.library`, with the server token header. A season key marks or clears its whole season on the server, which owns the leaf states. Succeed on any 2xx and map other statuses as [[specs/plex-source.spec#Library pages]].

### Direct playback

- Read `/library/metadata/{key}` and use the first media version with a part. Return container, size, duration, video codec, dynamic range when present (Dolby Vision, HDR10 or HLG from the stream's colour transfer), audio tracks and text subtitle tracks in provider order. Exclude bitmap and unrecognised subtitle codecs (INV-PLAYBACK-001).
- When opening by key alone, return the same response's row with the playback. Reject a response whose row lacks a valid key or nonblank title, or answers for another rating key.
- Build the stream URL on the chosen connection from the part key, accepting only a `/library/parts/` path without traversal, query or fragment. External text subtitles use a `/library/streams/` path the same way. Direct playback requests no decision, transcode or burn-in. Playback acceptance and buffering belong to the service and player (INV-PLAYBACK-002).

### Direct versions

- `PlexServerClient::play_versions(item)` returns the fresh row and every distinct direct version of the item from the one `/library/metadata/{key}` request that `play_item` makes, with the same row verification and errors. `direct_play` and `play_item` keep choosing the first playable version.
- A version is a media row whose first part passes the part checks of [[specs/plex-source.spec#Direct playback]]. Omit rows without one. Keep provider order, so the first entry is the plan `play_item` returns, and keep only the first row for each stream URL. Stop after 32 versions.
- Each entry pairs the media row's `height` in pixels with the complete direct plan built from that row and its first part alone: resume point, URL, container, size, duration, video codec, dynamic range, audio and text subtitle tracks. A missing, zero, negative, non-integer or oversized height is unknown and never rejects the row.
- Versions are direct only: no decision, transcode or other server's address. The caller chooses among them for the screen.

### Timed lyrics

- `PlexServerClient::timed_lyrics(item)` returns a track's lyric lines as millisecond offsets with plain text, in server order. An empty list means the track has no timed lyrics. Never fabricate or estimate a timing.
- Read `/library/metadata/{key}` fresh. Require a first row answering the requested rating key with type `track`, otherwise the response is malformed. Use the part direct playback chooses, and report no direct playback when none exists.
- Take that part's first stream of `streamType` 4. No such stream means no lyrics. Its key must be exactly `/library/streams/{id}` for the stream's own decimal identifier, on the chosen server, otherwise the response is malformed. Request only that path, with the server token header and JSON accepted. A 404 means no lyrics, because Plex lists provider lyrics it cannot serve.
- Read the first `Lyrics` entry. Without one, or unless `timed` is `true`, return no lines. Each `Line` needs a `startOffset`; offsets never decrease and never exceed the track's positive duration when known. Concatenate a line's `Span` texts, remove control characters and trim. Blank lines stay as timed gaps. Reject more than 5,000 lines or a line over 1,000 characters as malformed. Any violation rejects the whole response; never return partial timings.
- Keep lyric text, stream keys and tokens out of logs and error text.

### Server alternatives

- `PlexServerClient::alternative(item, session, delivery)` asks the chosen server for an HLS alternative only after the caller has tried direct playback or the viewer requested a conversion. `Delivery::Remux` copies the original video and audio into new segments, `Delivery::ConvertAudio` copies the video and converts the audio to AAC, and `Delivery::ConvertVideo` is the last resort that converts the video to H.264 and the audio to AAC. The caller tries them in that order and owns the player, manifests and attempt cancellation.
- The session is a hyphenated hexadecimal UUID, `8-4-4-4-12`, sent exactly as given. Reject a malformed session before any request.
- Read `/library/metadata/{key}` fresh. Require a row for the requested rating key whose first media version's first part is a safe `/library/parts/` path, which is the part direct playback chooses, and a video track in that part. Otherwise report no alternative without a decision. Never address another media or part index.
- Build one query for `/video/:/transcode/universal/decision` and `/video/:/transcode/universal/start.m3u8`: `path=/library/metadata/{key}`, `mediaIndex=0`, `partIndex=0`, `protocol=hls`, `fastSeek=1`, `directPlay=0`, `directStream` (1 except for `ConvertVideo`), `directStreamAudio` (1 only for `Remux`), `subtitles=none`, `session`, `X-Plex-Session-Identifier`, the identity fields with `X-Plex-Platform=Generic`, and `X-Plex-Client-Profile-Extra` with one MPEG-TS HLS video transcode target. The target names the part's video codec for copied video or `h264`, and the part's audio codecs for `Remux` or `aac`. Percent-encode every reserved byte, spaces as `%20`, because Plex reads `+` as a profile separator. The query holds no token.
- Send the decision with the server token header and the session header. Require all original stream rows to decode before sending a decision. Accept it only when the general decision code is 1000 or 1001, its first row answers the requested rating key and its first part's decision is `transcode` with a video stream and no delivered subtitles. A subtitle entry is permitted only with the explicit decision `ignore`, as returned by the local server with `subtitles=none`. The decision carries audio exactly when the part has an audio track. `Remux` requires copied video and audio; `ConvertAudio` requires copied video and audio converted to `aac`; `ConvertVideo` requires video converted to `h264` and audio converted to `aac`. Every stream needs a known decision, and a converted one names its codec. Anything else is no alternative. After a sent decision that is rejected, malformed or failed, stop that session once, ignoring the stop's outcome, and return the original failure.
- On acceptance return the `start.m3u8` address on the chosen connection with the same query. The player attaches the server token header and buffers the playlist (INV-PLAYBACK-002).
- Never pass a subtitle selection, request burn-in, change the user's per-part audio or subtitle selection, or alter any other server-wide setting. Text tracks keep their direct endpoints (INV-PLAYBACK-001).
- `PlexServerClient::stop_encoding(session)` sends `GET /video/:/transcode/universal/stop` with `session` set to the exact validated UUID and the server token header, discarding the transport’s bounded reply without decoding it. The caller stops every abandoned or finished alternative session.

### Server alternatives for a selected file

- `PlexServerClient::alternative_for_file(item, session, delivery, file)` follows [[specs/plex-source.spec#Server alternatives]] with the following selection and verification rules. The original `alternative` remains limited to media index zero.
- Match `file` exactly against the full `DirectPlay.url` built on the chosen connection for each media row's safe first part in fresh metadata. Keep the first match as in [[specs/plex-source.spec#Direct versions]]. Require a positive integer Plex part ID. Without a match or ID, return no alternative before sending a decision.
- Use that row's zero-based position in the original `Media` array as `mediaIndex` for both the decision and playlist, including skipped rows in the count. Keep `partIndex=0` and build the profile from that file. Require the decision's first part to carry the same ID as a JSON integer or its canonical decimal string. Plex can encode the same integer differently here and in metadata. Reject signs, leading zeroes, whitespace, fractions and overflow. A missing or different ID rejects the decision and stops the session once.

### Transport

- Use HTTPS with verified TLS, no redirects and no plaintext fallback. Bound each request to 15 seconds and each response body to 4 MiB. Classify non-success statuses before reading any body. Preserve timeouts while reading successful replies.
- Carry tokens only in the `X-Plex-Token` header, never in a URL (BP-SEC-019). Send the account token only to `plex.tv` and `clients.plex.tv`, and a server token only to the chosen connection. The player receives the stream URL and the token header separately.
- Distinguish rejected tokens, missing items, other HTTP failures, transport failures, malformed responses, invalid inputs, unreachable servers, unavailable direct playback and unavailable alternatives. Keep tokens, URLs and response bodies out of error text.

### Accepted couplings

- Plex lists title artwork in Image rows with type and url fields, as in Moonfin’s item mapper.

- File-specific alternatives rely on Plex indexing the unfiltered `Media` array and preserving the original numeric `Part.id` in the transcoder decision.

- Cross-library listings depend on Plex's comma-separated type filter, watched filter and descending sort fields as used by Moonfin's Plex items API. The server orders rows before paging.

- Server alternatives depend on the universal transcoder's decision, `start.m3u8` and `stop` routes, its `directPlay`, `directStream`, `directStreamAudio`, `subtitles` and `session` parameters, the `X-Plex-Client-Profile-Extra` `add-transcode-target` directive, and the decision's per-part and per-stream `decision` and `codec` fields as used by Moonfin's Plex playback API and Rivulet's network manager. Device verification of the copied streams and the absent burn-in belongs to the player task.

- Timed lyrics depend on Plex listing a track's lyrics as stream type 4 under `/library/streams/` and answering that route with JSON `Lyrics`, `timed`, `Line`, `startOffset` and `Span` text when JSON is accepted, as used by Moonfin's Plex items API and Rivulet's music network manager.

- The PIN, resources, sections, hub search, continue watching, timeline and part routes, the `MediaContainer` JSON shape with each media version's `height`, millisecond times and `X-Plex-Container-*` paging follow the Plex Media Server API and the Moonfin and Rivulet clients in the local checkouts described by [[research/media-sources]]. Use the platform trust roots via native-tls. Android builds bundle OpenSSL and load the device certificate directory. Keep hostname and chain verification enabled.

### Product boundary

- Read only the account's own servers and libraries. Exclude Plex discover, watchlist, recommendation hubs, promoted content and online sources (INV-PRODUCT-001).

## Covers

- `packages/plex-source/`

## References

- [Plex Media Server API](https://developer.plex.tv/pms/)
- [Moonfin Plex client at b01c250](https://github.com/Moonfin-Client/Moonfin-Core/tree/b01c2501e82a/packages/server_plex)
- [Rivulet Plex network manager at de00a5e](https://github.com/l984-451/Rivulet/blob/de00a5eb79f5/RivuletCore/Plex/PlexNetworkManager.swift)
