---
description: How Android TV hosts native video, consumes selected streams and reports playback facts to Rust.
tags: [specs, playback, android]
---

# Android video surface

The Android host connects Media3 to a supplied SurfaceView and optional native SubtitleView.
Rust owns selection, focus and controls as in [[architecture/platforms]] and [[specs/player.spec]].

## Rules

### Transport

List [[specs/tv-library.spec#External subtitles]] after embedded tracks in the same picker. Fetch only the chosen file on the text worker, with the original authenticated transport. Cap standalone files at 8 MiB and reject NUL bytes. Decode only the declared text formats. Wait until successful parsing before replacing the active track. Keep video playing on failure. Cancel on replacement, Off or close. Restore the same external file across a delivery change for this title. Mark external tracks once, even if the provider already supplies that label.

During Jellyfin HLS playback, request only the selected separate text track through the same restricted transport. Stream ASS through [[specs/player.spec#Styled dialogue]]. Limit the resulting WebVTT to 8 MiB, require a WebVTT header and ignore obsolete results. Preserve an unambiguous text selection when changing delivery. Original streams retain native embedded styling.

Keep YouTube startup in opening or buffering while recovering. Share three retries across temporary player lookup failures and pre-ready HTTP 403 or 410 recording responses. Stop loading a refused address immediately. Obtain a fresh plan after 250, 500 and 1000 ms respectively, with up to 125 ms jitter. Retry only transport failures, HTTP 408, 500, 502–504 and expired or refused media addresses. Keep the resume point, pause intent, queue entry and history session. Back or replacement invalidates queued work and late results. Never refresh a media plan after readiness, on a quality change, on live playback or on library streams. Keep existing failure controls and queue handling for permanent failures and exhausted recovery.

Read direct Google Video recordings using finite ranges of at most 2 MiB. Preserve the original signed URL and cache key. Verify each response’s Content-Range against the requested offset, final byte and stable total size. Never apply this to manifests, live segments or household servers.

- Accept only a validated plan. Rust rejects burn-in before open. Use the original video or combined stream and optionally merge a separate audio stream on the same timeline. Recognize HLS and DASH including YouTube manifest paths.
- For [[specs/live-tv.spec]] only, allow provider-directed HTTP(S) streams without custom headers or embedded authority credentials. Never downgrade HTTPS. Explain cleartext exposure at setup. All other sources retain the following policy.
- Validate HTTPS requests before transmission, including nested requests and up to five redirects. Permit the original origin or another HTTPS Google Video subdomain on port 443 for a Google Video source. For a Twitch master only, also allow HTTPS on port 443 under ttvnw.net as in [[specs/twitch.spec#Playback]]. Reject embedded credentials. Apply source headers only to their original origin. Never expose an endpoint, request header or exception to the controls.
- Authenticated server media must stay on the exact approved origin. Reject redirects and URL token parameters for streams with server credentials. Never attach those headers to a manifest on a different host.
- For Plex and Jellyfin movies and episodes, play the original first. On an unsupported container, codec or hardware decode failure during startup, try a remux, then conversion of audio only, then compatible video. Skip automatic conversion for transport, authorization or cancellation errors. Use the existing authenticated, same-origin transport for all HLS reads including child requests. Preserve position, pause state and rate. Discard stale replies on close and return once to the last working delivery if a manual change fails, even when the original file was the failed choice. Omit a repackaging option already observed to lose a required track.
- For separate YouTube recording tracks, decode WebVTT off the UI thread using the platform Media3 parser. Render the selected timed text at the observed playback position, including after seeks and speed changes. Discard any late result on replacement, cancellation or close.
- Bind the supplied native subtitle view separately. Start with subtitles off. Only select supported text tracks on request. Pass text cues without bitmaps and clear stale cues on disable, replacement or release.
- Media3 can convert subtitles into `application/x-media3-cues`. For that type, check the original MIME type in the first space-delimited field of `codecs`. Apply the same text allowlist as for direct tracks. Reject unknown origins, PGS, DVB and VobSub even after conversion.
- Fit the native surface to its host frame using the video and pixel aspect ratios. Preserve the full picture.
- Refit when either the video or host frame changes size. Defer sizing until both have positive dimensions. Remove the frame listener when the session ends.

For library file changes, request one version by active session and ordinal from [[specs/tv-library.spec#Direct versions]]. Reuse only that session’s original server header. Replace external text tracks and audio expectations with the selected version’s. Preserve compatible tracks by identity, never raw ordinal across files. Verify required tracks at ready and roll back once on failure. If a secondary file has selected video but no usable audio, request the same video with AAC once before rolling back. Keep the sidecars for that file. An end before readiness during replacement counts as a startup failure and must not advance the queue.

For YouTube recordings, keep approved alternative video and audio pairs on the serial resolver for this video only. Expose the height list, selected height and the names of distinct audio choices. Resolve a change by video ID, height and audio index without another player request. Keep the other dimension fixed. Accept only the current inventory and only pair alternative audio with separate direct video. Track zero is the default. If there is no menu, retain the original plan audio. Replace the native session at its current position and preserve the playback intent, speed, signed history session and separate captions. Commit a switch only when both audio and video are selected. On startup failure try the previous pair once. This includes a replacement ending before its first ready event. Only a committed recording can end normally. Ignore late changes after cancellation or replacement.

For public live TV playback, validate master variants with the native HLS parser before selection. Require an audio and video master, reject encrypted or advertising playlists, and constrain nested network requests as above. Start at the native live edge except for the prepared Twitch alternatives in [[specs/twitch.spec#Playback]]. Refresh the moving window without background downloading. Allow seeking only inside a seekable live window, from its first available segment to its native default live position. Recheck the bounds on commit. Jump to live restores the native default and resumes playback. Allow a supported resolution override and returning to automatic selection.

### Remembered playback choices

Keep explicit audio, subtitle (including Off), quality and playback speed choices in private device storage per viewer. YouTube recordings and live streams share one scope. Library videos use [[specs/tv-library.spec#Playback identity]]. Apply choices only when available. A missing or ambiguous choice leaves the normal default in effect without erasing the preference. Match tracks by language and role, using a label to disambiguate, never by position. Match recording audio by its unique source name, video by resolution, library files by unique technical characteristics and delivery by mode. Commit asynchronous choices after success only. Keep an in-progress source switch's current selections.

For alternate library files prefer an exact technical match, then a sole matching pixel height when other characteristics change. Never infer height from translated labels or filenames.

Viewer settings supply defaults. Subtitle styling, size and placement remain viewer-wide across all sources. Subtitle timing correction belongs only to the current playback. Persist no playback URLs, credentials, native track groups, transport sessions or raw provider IDs.

### Matroska attachments

For progressive library playback only, coalesce small extractor reads in a 64 KiB window inside the approved data source. Discard unread bytes on every open and close. Forward large reads directly when the window is empty. The cache, preview decoder and downloader keep their own read limits.

For direct household recordings, skip an unused Matroska Attachments element of at least 1 MiB by requesting an extractor seek to its exact end. Require a known file size and an in-bounds target. Otherwise let Media3 consume the element normally. Keep byte offsets, cue and track handling, styled dialogue and background downloads unchanged. Never apply this to sample data, manifests or YouTube.

### Seek previews

Keep elapsed time and the buffered extent sampling during timeline focus. Only the preview target owns the thumb while scrubbing.

For indexed Matroska recordings with large attachments, share the extractor’s first clear video track extent and completed per-track seek map with that session’s serial preview worker. Read the selected cluster directly through the same budgeted source. Give the native frame retriever a one-frame Matroska clip assembled in memory by the shared player. Preserve the original encoded sync sample. Never open a second network path or write the clip to storage. On a missing map use the original decoder path. On an unusable sample, show only the time.

Prefer validated public YouTube storyboard sheets for the current recording. Keep at most one sheet on a serial worker. Crop the cell matching the target time. When no sheet is available for a direct video, extract a scaled nearby sync frame through the same approved Media3 data source and read-only cache as the player. Never pass a URL or credentials to the frame decoder. Reject ignored nonzero HTTP ranges before the transport can discard bytes. Limit upstream reads to 24 MiB per request and 256 MiB per source, with a four-second deadline checked between reads, including cache hits. Bound elapsed time, decoded image size and work in flight. Reuse up to 4 MiB of recent container reads per active preview decoder so repeated metadata probes avoid redundant network traffic. Limit direct frames to 384 × 216. Release the retriever and thumbnails at replacement or close. Reject stale completions on target changes and never delay playback for previews. Display the time alone when no frame is available.

### Styled dialogue

Base subtitle size on the full player height minus safe margins, scaled by the viewer preference. Moving text above visible controls must not shrink it. Show loading feedback for slow recording caption requests only while pending. Match common three-letter library language codes to their two-letter equivalents.

Use the native subtitle parser for sample timing, alignment and position. For SSA and ASS, decorate text only, on the extraction thread. The shared Rust player reads bounded header and dialogue data. Apply runs using UTF-16 offsets only to matching text. Preserve native placement, overlapping dialogue and line breaks. Allow installed font families, foreground colors, emphasis, underlining, strikethrough and relative size. Keep one group per native event. For standalone ASS files, anchor highlights to the active subtitle interval and refresh at word boundaries even within an unchanged cue. Recompute from the current playback position after forward or backward seeks. Use the playback clock for karaoke highlights without enqueueing future events ahead of overlapping dialogue. Retain the first 128 KiB of complete header lines before the events section, excluding trailing editor data. Keep the original background and measure relative font size from the named line style. Debug diagnostics may count delivered spans without logging dialogue or font names. Match each original dialogue field after native override stripping and newline expansion. Suppress drawing-only cues individually and keep speech alongside drawings. Fall back to native text for oversized fields. Start the highlight clock as soon as timed spans arrive. Preserve the event start across overlap boundaries using sample-relative timestamps and stable event identifiers. Drop prior anchors on seek or track change. After seeking into overlapping Matroska packets, the earliest available group boundary may be later than the original karaoke start. Beyond 64 KiB per sample or 512 events and runs combined, use native parsing alone. Suppress repeated drawing-only fields even when they have the same text. Use ordinary native text on malformed or ambiguous styling, never a bitmap or video conversion. Do not load fonts from a remote path. Ignore unsupported transforms, blur and clipping.

### Lifetime and playback

- For on-demand video and music keep requesting up to fifteen minutes ahead. Target the smaller of three eighths of the managed heap or 72 MiB, reserving 120 MiB on the household Shield. Below 192 MiB or on live playback keep the smaller of one quarter or 48 MiB. Keep the one-second start and two-second restart thresholds. Only prepared Twitch alternatives change the live offset. Give the size target priority over time on high bitrate recordings. Keep the independent disk budget and lower download thread priority. The 192 MiB Shield heap reached 168 MiB with default buffering during 79 Mbps playback.
- Reuse released Media3 sample blocks across consecutive recordings for the same viewer. Retain at most 2 MiB while browsing. Drop the pool on pause, memory pressure or viewer change. Never share the allocator with a concurrent player, a live alternative or an unfinished release.
- Confirm speed changes against the player clock settings. Warn when the audio output reverts to normal speed and omit unachievable choices for that session.

- The activity calls on the main thread. Replacing or releasing playback cancels read-ahead and network requests and detaches the old player. Ignore callbacks from old sessions. Release is terminal and repeatable.
- Track media and subtitle requests until the response body closes. Cancel open bodies on retirement and reject late starts. Cancelling subtitles alone leaves media requests running. Stop obsolete preview reads. If the previous recording still holds the disk slot, keep trying at a reduced rate while the new session remains current.
- Each session owns its HTTP dispatcher and connection pool. Shut down the dispatcher and evict idle connections when the session ends without affecting another session.
- Start at the supplied nonnegative millisecond position, support pause and resume, absolute seek and finite positive speed through 1.75×. Report ready, buffering, ended or failed for the current player.
- Report playing, position, duration and contiguous buffered end in milliseconds. Unknown times read as zero. Never infer playback time from a byte percentage. A fully cached recording can report its full known duration.

### Playback diagnostics

On debuggable builds record first frame latency from native player open, readiness, subsequent buffering events (including seeks), output dimensions, rendered and dropped buffer counts and longest drop burst on release. Group one player open with a process-local sequence. Use monotonic elapsed milliseconds. Keep unavailable counts distinct from zero. Collect only aggregate measurements, including subtitle span and preview reader counts. Never include content, addresses, grant data, server responses or subscriber identifiers. Follow [[invariants/logging.invariants]].

### Disk read-ahead

Reuse the retained recording on its mounted volume. For a new recording choose one writable app cache, preferring the largest usable budget across internal storage and mounted removable volumes. Exclude emulated aliases. Prefer internal storage on a tie. Check media availability off the playback thread and fall back to the next candidate on initialization failure. Never request broad storage access, mount or modify a card, or count the same free bytes twice. Recheck on each open. Invalidate full-file coverage on removal.

Report the union of player memory and local cache as one continuous playable interval. Start at the current player buffer end. For direct files, look up the preceding extractor seek point, follow the contiguous committed cache span there and map back to the last covered time boundary. For split files take the common end. For a single muxed HLS recording follow complete playlist segments and their initialization data. Stop at the first gap. Never count another rendition, a pending write or overlapping seconds twice. Recheck on the disk worker while paused. Discard stale results on seek, replacement or volume loss. Without a reliable index or rendition match keep the engine measurement.

During foreground buffering give playback first access to the link. Pace independent downloads on the non-Pro Shield at 1 MiB/s per stream for playing 4K or less than eight seconds ahead, 6 MiB/s until twenty seconds ahead, then 12 MiB/s. Use 12 MiB/s while paused. Reevaluate with the observed buffer, including paused playback. Keep the full disk target. For a resumed direct recording, start at the player’s actual opened byte offset, then fill the prefix. A seek preview cannot change this offset. On resumed HLS recordings fetch the interval from the current time to the end first, then the earlier segments. Retry transient interruptions against the same committed segments. Verify complete contiguous coverage from zero through the known end before declaring the file complete. Never convert byte counts to playback time.

For Twitch, when the current position falls outside the moving live window, seek to the live edge and prepare again while preserving pause intent. Permit one recovery until ready again. Other errors retain the usual failure controls.

A transient network loss after readiness must not discard playable samples, tear down the player or immediately show a terminal error. On demand, retry temporary socket failures, timeouts, DNS loss, interrupted reads and HTTP 408, 500, 502, 503 and 504. Reopen against the same cache. Bound retries by count, back off up to two seconds between attempts and stop on retirement. Keep initial connection, authentication, unsupported media and live recovery separate. Retry interrupted direct disk reads within the same session without restarting completed ranges.

Write direct files through a session-owned cache writer. Check retirement before starting a queued download and before counting its completion. Cancellation, interruption and network failure leave a download incomplete. None may escape the worker or mark the recording fully buffered. Restore the worker interrupt flag on interruption.

- Keep one app-private recording across playback closes and process restarts. Stop network work on close. Release readers, writers and handles, retaining only committed fragments. Obtain a new authorized playback plan before reuse. Scope the opaque directory to the viewer, provider, account grant and original recording. Distinguish representations inside it. For Jellyfin ignore only the transient playback session parameter, keeping media source, conversion and track selection. Match rotating YouTube direct URLs only by video, format, modification stamp and content length. Never persist signed endpoints.
- Before caching another recording clear previous recording directories on accessible volumes. Wait for cancelled writers off the UI thread. Reconcile detached storage on next open after mounting. Never delete unrelated folders. Live playback uses a temporary cache that is cleared on close. Storage errors may disable caching without preventing playback. Limit foreground waiting for cache setup to 350 ms. Allow a late cache to join an active session for future reads and background filling. On demand only the worker writes fragments. Bypass a stalled cache when opening new foreground requests.
- Keep at least 512 MiB or 10 percent of the initial available space, whichever is larger, for the system. Bound fragments and recheck remaining space before writes. If no capacity remains, continue playback using the network.
- Cover recordings from the beginning through the end, including paired audio, independent of the initial seek. Keep prior bytes while they fit. On a live stream cache arriving segments and keep refreshing manifests. A read-ahead miss must not terminate viable playback.
- Verify on device using [[specs/player.spec#Hardware verification plan]]. Check a single recording, split audio and video, live manifest refresh, seek, replacement, release during startup, malformed URLs and low space. Compare the displayed buffer with stored ranges and engine events.

### Device dialogue check

The opt-in promotions check uses the public SponsorBlock lookup for a supplied video ID and a local silent recording of the matching duration. Verify seeks at the supplied paid and self-promotion positions, notice expiry, adjusted time and replay. Do not open a YouTube account or send watch reports.

On device, exercise playback completion against a mounted YouTube shelf. While its next page is pending, wait. After another shelf and then its own continuation arrive, skip unrelated cards and step both ways. Stop at the boundary and let an explicit queue entry take priority.

The separate scopes check uses an isolated Android preferences file to verify reopening a show, film collection and YouTube choices, track reordering, explicit Off and viewer isolation. Remove its own fixture after the check.

Exercise the actual extractor with two consecutive large attachment headers and no payload bytes available. Require exact byte jumps and end of input after the second jump.

Use an instrumentation-only ASS sample with adjacent four-second lines, an overlapping one-second phrase, duplicate drawing commands and mixed drawing and speech. Check the actual native parser and cue serialization before presenting text. Also pass styled separate dialogue through the streaming reader and native WebVTT decoder. Assert the exact foreground color, emphasis and escaped text. Exercise standalone ASS through the same subtitle cursor as external files, including seeks into and out of overlaps and the final clear. Verify half-second highlights through overlap and after simulated forward and backward seeks. Keep all fixtures and test controls outside the app APK.

## Covers

- `apps/tv/src/androidTest/kotlin/os/yaai/tv/BrowseCheck.kt`

- `apps/tv/src/main/kotlin/os/yaai/tv/PlaybackPreferences.kt`
- `apps/tv/src/test/kotlin/os/yaai/tv/PlaybackPreferencesTest.kt`
- `apps/tv/src/main/kotlin/os/yaai/tv/SourceTracks.kt`
- `apps/tv/src/main/kotlin/os/yaai/tv/HomeActivity.kt`
- `apps/tv/src/main/kotlin/os/yaai/tv/RecordingCaptions.kt`

- `apps/tv/src/main/kotlin/os/yaai/tv/SubtitlePreferences.kt`
- `apps/tv/src/test/kotlin/os/yaai/tv/SubtitlePreferencesTest.kt`

- `apps/tv/src/preview.rs`
- `apps/tv/src/main/kotlin/os/yaai/tv/IndexedPreview.kt`
- `apps/tv/src/test/kotlin/os/yaai/tv/IndexedPreviewTest.kt`

- `apps/tv/src/main/kotlin/os/yaai/tv/MatroskaRanges.kt`
- `apps/tv/src/test/kotlin/os/yaai/tv/MatroskaRangesTest.kt`

- `apps/tv/src/main/kotlin/os/yaai/tv/PreviewFrames.kt`
- `apps/tv/src/test/kotlin/os/yaai/tv/PreviewFramesTest.kt`

- `apps/tv/src/androidTest/kotlin/os/yaai/tv/DialogueCheck.kt`
- `apps/tv/src/androidTest/kotlin/os/yaai/tv/PromotionsCheck.kt`
- `apps/tv/src/androidTest/kotlin/os/yaai/tv/ScopesCheck.kt`

- `apps/tv/src/styled.rs`
- `apps/tv/src/main/kotlin/os/yaai/tv/StyledDialogue.kt`
- `apps/tv/src/test/kotlin/os/yaai/tv/StyledDialogueTest.kt`

- `apps/tv/src/main/kotlin/os/yaai/tv/RecordingRanges.kt`

- `apps/tv/src/main/kotlin/os/yaai/tv/VideoSurface.kt`
- `apps/tv/src/test/kotlin/os/yaai/tv/VideoSurfaceTest.kt`

- `apps/tv/src/main/kotlin/os/yaai/tv/PlaybackTrace.kt`
- `apps/tv/src/test/kotlin/os/yaai/tv/PlaybackTraceTest.kt`

- `apps/tv/src/main/kotlin/os/yaai/tv/BufferedRange.kt`
- `apps/tv/src/test/kotlin/os/yaai/tv/BufferedRangeTest.kt`

- `apps/tv/src/main/kotlin/os/yaai/tv/RecordingCache.kt`
- `apps/tv/src/test/kotlin/os/yaai/tv/RecordingCacheTest.kt`

- `apps/tv/src/main/kotlin/os/yaai/tv/PlaybackRecovery.kt`
- `apps/tv/src/test/kotlin/os/yaai/tv/PlaybackRecoveryTest.kt`
