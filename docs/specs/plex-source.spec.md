---
description: Plex PIN sign-in, server choice, library pages, search, resume points and direct playback metadata.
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
- Choose a connection by probing `GET {uri}/identity` with a 4 second limit. On concurrent transports probe up to six addresses together within one connection class, keeping the original priority when choosing among successes. Finish local probes before trying remote and finish remote before relay. Never send a token during a probe. The first connection whose `machineIdentifier` equals the server's wins. Report no reachable connection when none answers as that server.

### Library pages

- List `/library/sections` as libraries with key, title and kind: movie, show, artist or photo, and other for unknown types.
- Browse `/library/sections/{key}/all` and an item's `/library/metadata/{key}/children`, one page of up to 50 rows per call through the `X-Plex-Container-Start` and `X-Plex-Container-Size` headers. Advance by the raw number of rows received, including dropped rows. Stop on an empty page or on reaching `totalSize`. Reject a response whose `offset` differs from the requested start.
- Search with `GET /hubs/search` for a trimmed, nonblank query of at most 200 characters and a limit of 1 to 50 per hub. Flatten hub rows in order and drop rows Plex matched only through a related person or tag, marked by `reason`. Search returns one page.
- Read the user's resume list from `/hubs/continueWatching/items`.
- Request `includeGuids=1` on library pages, children, search and continue watching. For movies, shows and episodes, take external IDs only from the item's own `Guid[].id` entries. Recognise the schemes `imdb`, `tmdb` or `themoviedb`, and `tvdb` or `thetvdb` case-insensitively. Ignore unrelated namespaces, the primary Plex GUID and ancestor IDs.
- Preserve suffixes verbatim for [[specs/identity.spec]]. Keep identical repeats and mark conflicting values with an empty ID. Withhold all IDs on a malformed array or entry so the row stays separate.
- Preserve `editionTitle` including blanks and the optional inclusive episode `indexEnd` when supplied. A malformed edition or end prevents matching. Leave version absent because Plex media IDs and technical formats identify local playback options.
- Preserve source order, rating key, title, kind and available detail: year, summary, duration, resume position, watched state, parent and grandparent titles, indexes and artwork. Keep a rating key or library key only when it is decimal digits. Drop rows missing a valid key or nonblank title. Normalise zero or absent durations and offsets to absence. Keep artwork only as a `/library/` path on the chosen server.

### Recent, watched and music

- Read one page from the chosen server's `/library/all` with `includeGuids=1` and the same paging headers, item mapping and error handling as [[specs/plex-source.spec#Library pages]]. Preserve the server's total and advance by raw rows even when every row is dropped.
- Recent requests movies and episodes (`type=1,4`) sorted by `addedAt:desc`. Watched requests the same types with `unwatched=0` sorted by `lastViewedAt:desc`. Keep only movies and episodes, requiring a positive view count for Watched.
- Music requests tracks (`type=10`) sorted by `addedAt:desc`. Keep only tracks and leave external IDs absent. All three lists use the rating key to open a selection and check direct playback then.

### Resume points

- At open, use the fresh metadata response’s positive `viewOffset` in milliseconds. An omitted or zero offset starts from the beginning, even when the earlier listing had a resume point. Do not issue a second request.

- Report playback with `GET /:/timeline` carrying rating key, metadata key, state (`playing`, `paused` or `stopped`), position and duration in milliseconds and a caller-supplied session identifier. Clamp the position to the duration, because Plex rejects a report past the end.

### Direct playback

- Read `/library/metadata/{key}` and use the first media version with a part. Return container, size, duration, video codec, dynamic range when present (Dolby Vision, HDR10 or HLG from the stream's colour transfer), audio tracks and text subtitle tracks in provider order. Exclude bitmap and unrecognised subtitle codecs (INV-PLAYBACK-001).
- When opening by key alone, return the same response's row with the playback. Reject a response whose row lacks a valid key or nonblank title, or answers for another rating key.
- Build the stream URL on the chosen connection from the part key, accepting only a `/library/parts/` path without traversal, query or fragment. External text subtitles use a `/library/streams/` path the same way. Request no decision, transcode or burn-in. Playback acceptance and buffering belong to the service and player (INV-PLAYBACK-002).

### Transport

- Use HTTPS with verified TLS, no redirects and no plaintext fallback. Bound each request to 15 seconds and each response body to 4 MiB.
- Carry tokens only in the `X-Plex-Token` header, never in a URL (BP-SEC-019). Send the account token only to `plex.tv` and `clients.plex.tv`, and a server token only to the chosen connection. The player receives the stream URL and the token header separately.
- Distinguish rejected tokens, missing items, other HTTP failures, transport failures, malformed responses, invalid inputs, unreachable servers and unavailable direct playback. Keep tokens, URLs and response bodies out of error text.

### Accepted couplings

- Cross-library listings depend on Plex's comma-separated type filter, watched filter and descending sort fields as used by Moonfin's Plex items API. The server orders rows before paging.

- The PIN, resources, sections, hub search, continue watching, timeline and part routes, the `MediaContainer` JSON shape, millisecond times and `X-Plex-Container-*` paging follow the Plex Media Server API and the Moonfin and Rivulet clients in the local checkouts described by [[research/media-sources]]. Use the platform trust roots via native-tls. Android builds bundle OpenSSL and load the device certificate directory. Keep hostname and chain verification enabled.

### Product boundary

- Read only the account's own servers and libraries. Exclude Plex discover, watchlist, recommendation hubs, promoted content and online sources (INV-PRODUCT-001).

## Covers

- `packages/plex-source/`

## References

- [Plex Media Server API](https://developer.plex.tv/pms/)
- [Moonfin Plex client at b01c250](https://github.com/Moonfin-Client/Moonfin-Core/tree/b01c2501e82a/packages/server_plex)
- [Rivulet Plex network manager at de00a5e](https://github.com/l984-451/Rivulet/blob/de00a5eb79f5/RivuletCore/Plex/PlexNetworkManager.swift)
