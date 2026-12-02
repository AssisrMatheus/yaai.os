---
description: Bind the sample library and theme projections to a Linux GPUI window.
tags: [specs, ui, linux]
---

# GPUI adapter

The Linux shell composes the fixture service and opens [[screens/sample-library.screen]] using the paired renderer and platform in [[research/gpui]].

## Rules

- Resolve theme-owned typography, outline widths, selection marker and disabled appearance when the active theme or mode changes. The renderer translates the resolved values to GPUI units. Keep rem-based type responsive to the viewing-distance class.

- Launch the YouTube proof of concept with `cargo run -p yaai-linux -- --youtube`. This standalone launch mode reads Google TV OAuth client configuration from the environment. Device verification uses the system link handler; video activation uses the native playback adapter described below.

### YouTube native playback POC

- Owner decision 2026-12-02: this POC overrides ADR restrictions on native YouTube playback. Keep authorized device sign-in and liked-video metadata; stream the explicitly selected video without a browser player, advertisements or recommendations.
- Accepted coupling: invoke installed mpv (0.42 or newer) and its yt-dlp hook. yt-dlp resolves current YouTube formats, signatures and request headers; mpv streams and synchronizes separate video and audio without downloading or transcoding a whole file. Require current yt-dlp with EJS and Node.js 20 or newer on PATH; explicitly select Node for extraction. Bound extraction requests to 15 seconds with one retry.
- Request hardware decoding with software fallback. Use a separate native playback window for this MVP. Do not claim fastest playback or verified hardware decoding without measurements. The shared player negotiation contract remains unchanged; this isolated POC does not implement that backend.
- Accept only a canonical HTTPS YouTube watch URL with an eleven-character video ID. Pass arguments directly, disable user mpv configuration and playlists, and never pass OAuth tokens or client secrets to the player. OAuth authorizes the library only; private, age-restricted or provider-blocked streams may fail.
- Map OK/Enter to pause/resume, Left/Right to seek, Up/Down to volume and Back/Escape to quit playback. Disable player text overlays and automatic subtitle loading for this POC; subtitles are never burned into the picture.
- Own one child process at a time. Wait off the UI thread, terminate and reap on cancellation, app closure, wait failure or the bounded session deadline (24 hours). Keep subprocess diagnostics out of logs because they may contain signed URLs. Missing dependencies and unsuccessful playback are recoverable screen results.
- Playback preserves page data, thumbnails and selected-row focus. On normal exit return to Ready; on failure retain the list and offer retry by reactivating the title. Closing the library cancels active playback and joins the worker.
- Back received by the library while playback is active cancels only that playback and returns to the retained page. This cancellation scope is separate from session shutdown, including when the desktop declines to focus the new player window.
- Observe the session through mpv's JSON IPC on a socket inside a private, owner-only directory created per session and removed after the player is reaped. Accept only position and duration property changes from it, and bound each pending line. If the socket cannot be created or connected within 10 seconds, or the connection fails, playback continues without skipping or progress.
- Report confirmed progress to the worker that started playback: the position mpv last reported, with the duration when known. Report again after the position moves 10 seconds from the last report, and once more when the session ends with any unreported position. The player never receives OAuth data; the worker owns the account history write.

### Community services

- Accepted coupling: the public DeArrow branding and thumbnail APIs, the SponsorBlock skip-segment API, their hash-prefix lookups and response fields, and mpv's JSON IPC `observe_property`, `property-change` and `seek` messages.
- Implements the DeArrow and SponsorBlock behaviours of [[screens/youtube-home.screen]]. Both are credential-free: send no cookies, authorization headers or account data, follow no redirects, verify certificates, and allow only HTTPS on `sponsor.ajay.app` and `dearrow-thumb.ajay.app` without ports or user information. Bound each request to 5 seconds, abort it on cancellation, and cap bodies at 1 MiB for JSON and 2 MiB for images.
- Look up branding and segments by the first four hexadecimal characters of the video ID's SHA-256, then select the selected video's entry locally, so these lookups do not name the video. A community thumbnail request names the video and timestamp, and is made only for a thumbnail that branding selected.
- Branding offers the first community title and the first community thumbnail that are locked or not voted below zero. Remove the `>` formatting markers, collapse whitespace, and drop empty or control-character titles. A missing entry or a not-found response is an empty branding; the screen keeps the original title and thumbnail for any part that is absent or failed.
- Thumbnail bytes are returned only for a successful response with an image content type.
- When SponsorBlock is enabled, fetch `sponsor` segments with the `skip` action in parallel with player start. Skip each segment of at least one second once per session by seeking to its end when the confirmed position is inside it, unless the segment's recorded video duration differs from the player's by more than two seconds. A failed or cancelled lookup leaves the video playing without skips.

### Sample library

- Open Hearth with the first item focused by default. Orbit opens at its category rail. Route keyboard arrows, Enter and Escape through the same message dispatcher as control activation.
- Use the active theme's component projection and the catalogue for visible text. Changing locale or mode refreshes visible content.
- Retain separate cached collection and focus entities. A focus move within the viewport updates its decoration. Materialise the visible subset of the 10,000-title fixture.
- Scale the base type, controls and viewport together on TV-sized displays. At 720p, 1080p and 2160p, the default layout shows 12 titles. At 800 × 480 it shows seven.
- On a narrow portrait window, give the collection and settings the full safe width, place settings below the list, and reserve space for a wrapped language label, status and task actions. Retain the language action’s six-button route after reflow.
- Submit selection commands to the command runner and return each terminal result to its issuing screen.
- With `YAAI_BENCH_TRACE=1`, report cumulative render counts and the current visible row, logical item and live element counts to standard error outside render.

## Covers

- `apps/linux/`
- `packages/ui-gpui/`

## References

- [SmartTube](https://github.com/yuliskov/SmartTube)
- [MediaServiceCore](https://github.com/yuliskov/MediaServiceCore)
- [mpv manual](https://mpv.io/manual/stable/)
- [yt-dlp EJS](https://github.com/yt-dlp/yt-dlp/wiki/EJS)
