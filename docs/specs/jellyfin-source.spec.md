---
description: Jellyfin authentication, library pages, resume points, direct playback metadata, server-converted video alternatives, playback reports and synchronized lyrics.
tags: [specs, sources]
---

# Jellyfin source

The adapter reads the configured household server on a blocking worker. The composition root supplies the device identity and owns session persistence. See [[architecture/layers]] and [[specs/player.spec]].

## Rules

### Session

- Preserve the configured server path prefix. Require an explicit HTTP or HTTPS URL without user information, query or fragment. Reject missing authorities, control characters and backslashes before URL normalisation. Use verified TLS for HTTPS, with no fallback or redirects.
- Post the username and password to `Users/AuthenticateByName` with a MediaBrowser device identity. Restore a session from its server, device, user identifier and access token. Send that token only in the authorization header. Keep credentials, URLs and response bodies out of diagnostics.
- Bound each metadata request to 15 seconds and each response to 4 MiB. Distinguish rejected credentials, HTTP failures, transport failures, malformed responses, bad inputs and unavailable direct playback.

### Quick Connect

- Post the same device identity to `QuickConnect/Initiate`. Give the UI only the six-digit code. Retain the nonempty secret on the worker. Omit both values from diagnostics.
- The caller schedules polls and supplies monotonic elapsed time since initiation. Drop the challenge to cancel. At ten minutes return expired without a request.
- Each earlier poll posts the secret in JSON to `Users/AuthenticateWithQuickConnect`. A 404 from this operation means no authorized session yet. On success validate the same user and access token as password login. A 401 or 403 indicates denied or disabled access. Other failures remain distinct from pending.

### Library pages

- Keep positive picture height from a listing's optional `Height` when supplied. An absent, conflicting or malformed height is unknown.

- Treat a BoxSet as a browsable folder. To discover collections independently of user view labels, read a paged recursive `Items` query with `IncludeItemTypes=BoxSet`. Browse its members as immediate children.

- Retain an episode's valid `SeriesId`. For movies prefer a numeric `TmdbCollection` provider ID, then use the authenticated `Items/{id}/Collections` read to identify a single visible BoxSet. Missing support, ambiguity and failed reads leave the movie ungrouped. See [[specs/tv-library.spec#Playback identity]].

Keep the validated parent key for episodes and tracks only. Playback may read the first page of that season or album on demand, without mutating the browse stack. Missing or malformed parent identity yields no suggestions. Never substitute title matching.

For queued playback reload the single item through the authenticated recursive Items query with its exact Ids filter. Reject missing, mismatched, ambiguous or paged replies before resolving playback.

- Ask for child counts. Skip only ordinary folders explicitly reporting zero children, without changing raw cursor advancement. Keep albums, user views, collection folders and unknown counts.

- List `UserViews`, browse immediate children through `Items`, search recursively with a nonblank encoded term, and request recent playable items in descending creation order. Use `UserItems/Resume` for the user's resume list.
- Request `ProviderIds` alongside `Overview` and `ChildCount` on `Items` and `UserItems/Resume` pages.
- For movies, series and episodes, read item-level `IMDb`, `TMDb` and TVDB IDs only from the item's own `ProviderIds` object (`Imdb`, `Tmdb`, `Tvdb`, matched ASCII case-insensitively) before collapsing duplicate JSON object keys. Ignore unrelated namespaces and never substitute series, season or parent IDs. Preserve string values verbatim for [[specs/identity.spec]]. Keep identical repeats, mark conflicting or non-string entries for a supported namespace with an empty ID, and withhold all IDs when `ProviderIds` is not an object or repeats inconsistently.
- Preserve `IndexNumberEnd` on episodes when supplied as an unsigned 32-bit integer, including zero or inverted bounds for [[specs/identity.spec]] to reject. Withhold all external IDs when an item's non-null `ProductionYear`, an episode's non-null `ParentIndexNumber`, `IndexNumber` or `IndexNumberEnd`, or a repeated matching-evidence field on the row is malformed or conflicting so the row stays separate. Leave `edition` and `version` absent because Jellyfin exposes no comparable release edition or version metadata on `BaseItemDto`.
- Request one page of up to 50 items per call. Advance by the raw number of records received, including dropped rows. Stop on an empty page or reaching the reported total. Reject mismatched offsets.
- Read an optional movie or series logo from `ImageTags.Logo`. Form the tagged `Items/{id}/Images/Logo` address on the configured origin.
- Preserve source order, identity, title, kind, available detail and resume position. Drop rows missing a valid identifier or title. Normalise positive ticks to durations and zero to absence. Construct primary artwork URLs on the configured server only. For films and series with a nonblank first BackdropImageTags entry also build Items/{id}/Images/Backdrop/0 on that server. Encode the tag as a query value only.

### Discovery collections

- Keep `recent` returning mixed recently added playable items in descending creation order.
- Expose `recent_video(cursor)`, `watched(cursor)` and `music(cursor)` on `Jellyfin` with the same `Option<Cursor>` pagination, `Page` result, `UserId` scoping, authorization header, origin checks, identity-metadata decoding and raw cursor advancement as [[specs/jellyfin-source.spec#Library pages]].
- `recent_video` queries `Items` recursively with `IncludeItemTypes=Movie,Episode`, `ExcludeLocationTypes=Virtual`, `SortBy=DateCreated` and `SortOrder=Descending`. Keep only playable movies and episodes, dropping other kinds, `LocationType` `Virtual` or `Offline`, placeholders, and malformed or conflicting location or placeholder fields without changing raw cursor advancement.
- `watched` queries `Items` recursively with `IncludeItemTypes=Movie,Episode`, `ExcludeLocationTypes=Virtual`, `Filters=IsPlayed`, `SortBy=DatePlayed` and `SortOrder=Descending`. Keep only playable movies and episodes whose `UserData.Played` is unambiguously `true` before JSON map collapse, without changing raw cursor advancement.
- `music` queries `Items` recursively with `IncludeItemTypes=Audio`, `ExcludeLocationTypes=Virtual`, `SortBy=DateCreated` and `SortOrder=Descending`. Keep only playable audio tracks, leaving external IDs absent and keeping same-server primary or parent-album artwork, without changing raw cursor advancement.

### Direct playback

- Read `Items/{id}/PlaybackInfo` for audio or video. Use the first eligible direct source, with container, video codec and dynamic range when present, audio tracks and embedded text tracks in provider order. Exclude bitmap and unrecognised subtitle formats (INV-PLAYBACK-001). Return external text tracks separately for video. Build their addresses like the video alternatives from the same item, source and numeric stream index. Ignore supplied file paths and delivery URLs. Never mix sidecars into the embedded stream ordering. Retain IsForced and IsHearingImpaired even when the label omits the role.
- `Jellyfin::play_versions(item)` returns `(height, Direct)` pairs from the same single `PlaybackInfo` read, one per distinct eligible source identifier (first occurrence wins, compared ASCII case-insensitively) in provider order, so the first pair is the version `playback` picks. Stop after 32 eligible versions. Omit sources that are not directly playable, require opening, or lack a valid identifier or container. Each `Direct` carries that version's own audio, embedded text and external text tracks. The height, codec and dynamic range belong to the first internal video stream even if its codec is unknown. The height is that stream's positive `Height` in pixels; a missing, zero, negative, oversized or non-integer value, or an audio item, gives an unknown height. Return unavailable when no version qualifies. The caller chooses among versions; the adapter never transcodes for this list.
- Build a static `Audio` or `Videos` stream URL on the configured server with its media source identifier. Ignore server-provided paths, transcode URLs and redirects. Pass authorization separately to a trusted player worker that disables redirects. Playback acceptance and buffering belong to the service and player.

### Video alternatives

- Build separate ASS addresses for ASS or SSA and WebVTT addresses for other accepted text. Build these only for accepted text tracks on that timeline. Use the configured server prefix and validated item, source and stream index. Do not fetch text during negotiation.
- `Jellyfin::alternative(timeline, session, mode, audio)` builds a server-converted HLS address for the timeline's video item and media source when direct playback fails or the viewer requests conversion. `Delivery::Remux` copies the original video and audio into MPEG-TS segments. `Delivery::ConvertAudio` copies the video and converts the selected audio to stereo AAC at 192 kbit/s. `Delivery::ConvertVideo` is the last resort: H.264 at most 1920×1080 and 8 Mbit/s with the same AAC audio. Automatic recovery tries them in that order after direct playback. MPEG-TS avoids invalid negative fragment decode timestamps observed with copied HEVC on the Shield.
- Build `Videos/{item}/main.m3u8` on the configured server with `DeviceId`, `PlaySessionId`, `MediaSourceId`, `SegmentContainer=ts` for copied video or `mp4` for converted video, `SubtitleMethod=External`, `SubtitleStreamIndex=-1`, `AlwaysBurnInSubtitleWhenTranscoding=false`, the mode's codec options and `AudioStreamIndex` when an audio track is given. Never pass a subtitle selection: text tracks keep their separate direct or text endpoints (INV-PLAYBACK-001). Never read server-provided URLs, send a request or place credentials in the address. The trusted player worker attaches the session authorization header, disables redirects and buffers the playlist's segments (INV-PLAYBACK-002).
- The session must be a hyphenated hexadecimal UUID that differs case-insensitively from the timeline's bound session. Reject a timeline whose start was accepted and not yet stopped: the caller reports the previous attempt's stop first. On success bind the timeline to the new session, reset it to an unstarted timeline and report `DirectStream` for `Remux` or `Transcode` otherwise. A rejected call leaves the timeline unchanged.
- `Jellyfin::stop_encoding(session)` deletes `Videos/ActiveEncodings` for this device and the exact validated UUID session, with the session authorization header and without reading the body. The caller stops each abandoned or finished alternative session, including one that never started.
- Jellyfin may still copy a stream the user is not permitted to convert. The player validates what it receives.

### Playback reports

- Keep one timeline per opened direct stream, holding its item and media source. Bind it to the first valid play session reported, or to the session a video alternative supplies. Reject a different session without a request or a change.
- Send the observed media clock only. The first playing report posts `Sessions/Playing`. Later playing and paused reports post `Sessions/Playing/Progress` with the pause flag. A stop posts `Sessions/Playing/Stopped` and ends the timeline even when the request fails. A pause or stop before an accepted start sends nothing. A failed start is retried by the next playing report.
- Convert milliseconds to 100 ns ticks, clamp to a known nonzero duration and saturate at the signed 64-bit limit. Report `DirectPlay` until a video alternative changes the method.
- Authorize with the session header only. Never read the reply body. Keep the session token out of the body, URL and diagnostics.

### Playback order

Retain the unambiguous Played flag on each episode for Home focus.

Home may request the same numbered episodes from a validated series handle without a current item. Playback still requires membership.

Use the verified series episode listing across seasons in season and episode order, or the unique visible box set in server order. Keep only the current kind, require the current item and reject incomplete listings beyond 64 pages.

### Watched state

- `set_watched(item, watched)` marks a movie, episode or whole season played or unplayed for the authenticated user. Act only on those three kinds and reject any other before a request. `POST UserPlayedItems/{id}` marks it played and `DELETE UserPlayedItems/{id}` clears it, scoped by `UserId` with the session authorization header and no body read. The server marks or clears every episode of a season in the one request. Succeed on any 2xx and map other statuses as [[specs/jellyfin-source.spec#Playback reports]].

### Synchronized lyrics

- Read `Audio/{id}/Lyrics` on the configured server with the session authorization header only, with no query string, no redirects, and the session timeout and 4 MiB body limit. Return an empty list on HTTP 404 or when lyrics are absent or untimed (`Metadata.IsSynced` false or no timed lines).
- Bound responses to at most 16,384 lyric lines and at most 4,096 word cues per line. Reject malformed JSON, missing `Lyrics` arrays, excessive line counts, negative line timestamps and tick overflows as `InvalidResponse`.
- Convert Jellyfin 100 ns ticks to absolute media-clock durations, applying `Metadata.Offset` when present (positive values advance lyrics and negative values delay them, clamping shifted pre-zero starts to zero). Sort timed lines stably by start time and preserve timed blank lines and internal spacing.
- Translate UTF-16 cue indices to Rust UTF-8 byte ranges into each line's text. Validate cue bounds, UTF-16 scalar boundaries, non-overlapping forward ranges, and strictly increasing non-overlapping cue timestamps at or after the line start; drop cues that ended at or before media start zero after offset adjustment. When a line's cues are malformed or exceed the per-line limit, discard that line's cues and keep the line.
- Keep lyric text, credentials, URLs and response bodies out of diagnostics, including `Debug` output and errors.

### Accepted couplings

- Jellyfin image tags name the Logo image type.

- Follow the Jellyfin API controllers in the local checkout described by [[research/media-sources]]. The adapter depends on PascalCase JSON, 100 ns ticks, `ItemFields.ProviderIds`, `BaseItemDto.IndexNumberEnd`, `BaseItemDto.LocationType`, `BaseItemDto.IsPlaceHolder`, `ItemFilter.IsPlayed`, `ItemSortBy.DatePlayed`, `LocationType.Virtual` (`ExcludeLocationTypes=Virtual`), `UserItemDataDto.Played`, playstate session routes, total record counts, MediaBrowser authorization, static stream routing, `SubtitleController` (`Videos/{item}/{source}/Subtitles/{index}/Stream.vtt` and `Stream.ass`), `DynamicHlsController` (`Videos/{itemId}/main.m3u8` and its codec, copy, size, bitrate and subtitle query options), `HlsSegmentController` (`DELETE Videos/ActiveEncodings` by device and play session), `PlayMethod` (`DirectPlay`, `DirectStream`, `Transcode`) and `LyricsController` (`Audio/{id}/Lyrics`, HTTP 404 for absent lyrics, `LyricDto` with UTF-16 cue indices and optional `Metadata.Offset` ticks).
- Jellyfin's `QuickConnectManager.GetAuthorizedRequest` looks up an already approved session and throws a resource-not-found exception until approval. Poll that exchange directly because the separate status route puts the secret in the query string. An unknown challenge and a pending challenge are indistinguishable until the local deadline.

## Covers

- `packages/jellyfin-source/`
