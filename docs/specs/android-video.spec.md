---
description: How Android TV hosts native video, consumes selected streams and reports playback facts to Rust.
tags: [specs, playback, android]
---

# Android video surface

The Android host connects Media3 to a supplied SurfaceView and optional native SubtitleView.
Rust owns selection, focus and controls as in [[architecture/platforms]] and [[specs/player.spec]].

## Rules

### Transport

Read direct Google Video recordings using finite ranges of at most 2 MiB. Preserve the original signed URL and cache key. Verify each response’s Content-Range against the requested offset, final byte and stable total size. Never apply this to manifests, live segments or household servers.

- Accept only a validated plan. Rust rejects burn-in before open. Use the original video or combined stream and optionally merge a separate audio stream on the same timeline. Recognize HLS and DASH including YouTube manifest paths.
- Validate HTTPS requests before transmission, including nested requests and up to five redirects. Permit the original origin or another HTTPS Google Video subdomain on port 443 for a Google Video source. Reject embedded credentials. Apply source headers only to their original origin. Never expose an endpoint, request header or exception to the controls.
- Authenticated server media must stay on the exact approved origin. Reject redirects for streams with server credentials. Never attach those headers to a manifest on a different host.
- For separate YouTube recording tracks, decode WebVTT off the UI thread using the platform Media3 parser. Render the selected timed text at the observed playback position, including after seeks and speed changes. Discard any late result on replacement, cancellation or close.
- Bind the supplied native subtitle view separately. Start with subtitles off. Only select supported text tracks on request. Pass text cues without bitmaps and clear stale cues on disable, replacement or release.
- Media3 can convert subtitles into `application/x-media3-cues`. For that type, check the original MIME type in the first space-delimited field of `codecs`. Apply the same text allowlist as for direct tracks. Reject unknown origins, PGS, DVB and VobSub even after conversion.
- Fit the native surface to its host frame using the video and pixel aspect ratios. Preserve the full picture.
- Refit when either the video or host frame changes size. Defer sizing until both have positive dimensions. Remove the frame listener when the session ends.

For public live TV playback, validate master variants with the native HLS parser before selection. Require an audio and video master, reject encrypted or advertising playlists, and constrain nested network requests as above. Start at the native live edge. Refresh the moving window without background downloading. Allow a supported resolution override and returning to automatic selection.

### Lifetime and playback

- Target at most a quarter of the managed heap or 48 MiB for Media3 sample queues, whichever is smaller. Give the size target priority over time on high bitrate recordings. Keep the independent disk budget and lower download thread priority. The 192 MiB Shield heap reached 168 MiB with default buffering during 79 Mbps playback.
- Confirm speed changes against the player clock settings. Warn when the audio output reverts to normal speed and omit unachievable choices for that session.

- The activity calls on the main thread. Replacing or releasing playback cancels read-ahead and network requests and detaches the old player. Ignore callbacks from old sessions. Release is terminal and repeatable.
- Each session owns its HTTP dispatcher and connection pool. Shut down the dispatcher and evict idle connections when the session ends without affecting another session.
- Start at the supplied nonnegative millisecond position, support pause and resume, absolute seek and finite positive speed through 1.75×. Report ready, buffering, ended or failed for the current player.
- Report playing, position, duration and contiguous buffered end in milliseconds. Unknown times read as zero. Never infer playback time from a byte percentage. A fully cached recording can report its full known duration.

### Disk read-ahead

During foreground buffering give playback first access to the link. Pace independent downloads on the non-Pro Shield at 1 MiB/s for 4K or a low buffer and 6 MiB/s otherwise per stream. Reevaluate with the observed buffer, including paused playback. Keep the disk target and continue from the beginning.

Cancellation, interruption and network failure leave a download incomplete. None may escape the worker or mark the recording fully buffered. Restore the worker interrupt flag on interruption.

- Use one app-private disk cache per open. Reuse it for both playback and background downloads. Discard it on replacement or release. Never share entries with another profile. Cache identifiers are opaque and redirect metadata excludes signed endpoints.
- Keep at least 512 MiB or 10 percent of the initial available space, whichever is larger, for the system. Bound fragments and recheck remaining space before writes. If no capacity remains, continue playback using the network.
- Read recordings from the beginning through the end, including paired audio, independent of the initial seek. Keep prior bytes while they fit. On a live stream cache arriving segments and keep refreshing manifests. A read-ahead miss must not terminate viable playback.
- Verify on device using [[specs/player.spec#Hardware verification plan]]. Check a single recording, split audio and video, live manifest refresh, seek, replacement, release during startup, malformed URLs and low space. Compare the displayed buffer with stored ranges and engine events.

## Covers

- `apps/tv/src/main/kotlin/os/yaai/tv/RecordingRanges.kt`

- `apps/tv/src/main/kotlin/os/yaai/tv/VideoSurface.kt`
- `apps/tv/src/test/kotlin/os/yaai/tv/VideoSurfaceTest.kt`
