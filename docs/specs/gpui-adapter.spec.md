---
description: Bind the sample library and theme projections to the Linux and macOS GPUI window.
tags: [specs, ui, linux, macos]
---

# GPUI adapter

The desktop shell composes the fixture service and opens [[screens/sample-library.screen]] using the paired renderer and platform in [[research/gpui]].

## Rules

- Before starting workers or the renderer, every app launch loads dotenv files from known build-time workspace roots, independent of the working directory. Preserve inherited environment values; then prefer `apps/native/.env.local`, `apps/native/.env`, root `.env.local`, root `.env`, `packages/ui-gpui/.env.local`, and `packages/ui-gpui/.env`, in that order. Missing files are optional; unreadable or malformed files stop startup with a diagnostic naming the file but never its contents. Parse dotenv assignments without executing shell commands.
- On macOS development builds, enable the paired GPUI platform's `font-kit` feature automatically so visible text renders without extra build flags. Keep Linux platform features unchanged.
- The sample application's `dev` script forwards theme and gallery arguments to the application, not Cargo.
- Resolve theme-owned typography, outline widths, selection marker and disabled appearance when the active theme or mode changes. The renderer translates the resolved values to GPUI units. Keep rem-based type responsive to the viewing-distance class.

- Opening the app with no arguments launches the YouTube MVP proof of concept (`cargo run -p yaai-native` or `pnpm --filter @yaai/native dev`); no `--youtube` flag is required. Explicit sample theme or gallery arguments retain the sample-library tools. The default app reads Google TV OAuth client configuration from the environment. Device verification uses the system link handler; video activation uses the native playback adapter described below.

### Vision presentation

- The default YouTube app, sample library (`--theme vision`) and gallery (`--gallery`) use [[components/vision-choice.component]] and the same [[specs/token-machinery.spec#Vision roles]]. Keep content on a deep canvas with a single bold heading, quieter status text and a warm filled focus target. Reserve the accent for persistent state and playback progress. Separate names and values with space or layout. Use the same translated quality label with the confirmed resolution for display and accessibility.
- Glass uses a lighter upper edge and a graduated translucent backing on panels, without reading video pixels. Opaque removes transparency without moving any controls. The standalone YouTube app starts in Glass. Launch it with `--opaque` to use the solid material. Keep artwork at its native aspect inside the slot. Focus and mode changes are immediate, including with reduced motion.
- Keep the moving title and its selection mark together in the cached focus layer. The underlying visible list stays cached on ordinary focus changes.

### YouTube native playback POC

- Owner decision 2026-12-02: this POC overrides ADR restrictions on native YouTube playback. Keep authorized device sign-in and liked-video metadata; stream the explicitly selected video without a browser player, advertisements or recommendations.
- Owner decision 2026-12-02: bundle playback dependencies with the app. Load app-owned libmpv 0.42.0 and standalone yt-dlp 2026.11.23 with EJS, and explicitly select bundled Bun (root `.bun-version`) for extraction. Resolve playback dependencies from the executable's sibling `playback/` directory, never the working directory or system PATH. Bundle libmpv and its dependent libraries; build machines provide libmpv 0.42.0, while end users need no installed player. Development and release scripts prepare this directory using [[tooling/playback-runtime.tool]]; distribute it together with the executable. No runtime downloads or user-installed playback tools are required. yt-dlp resolves YouTube formats, signatures and request headers; mpv synchronizes separate video and audio without transcoding, and starts playback before the whole file arrives. Prefer source resolution up to 720p on entry, falling back to the smallest higher resolution when required. Bound extraction requests to 15 seconds with one retry.
- Owner decision 2026-12-02: render native playback inside the existing app window, replacing the library view until completion or Back. Never open a player window. Use libmpv software render API to produce BGRA frames for GPUI, with hardware decoding and copy-back where available. This portable POC initially prefers 720p and renders the active video at its display dimensions, scaled to fit within 3840 × 2160. Flatten track-based editions so every selectable resolution is visible. The quality picker selects among libmpv video tracks in the current session. The output is SDR; HDR fidelity and zero-copy GPU integration are unverified. Bound frame delivery to one pending frame and input to eight pending commands. Rendering and extraction stay on the session worker. Render directly into the BGRA buffer owned by each GPUI frame. Skip rendering while a picture is pending and count render time toward the polling interval. Per-frame image allocation is a known POC cost. Do not claim fastest playback or verified hardware decoding without measurements. The shared player negotiation contract remains unchanged; this isolated POC does not implement that backend.
- Buffer the whole video ([[invariants/playback.invariants]]). Enable the libmpv demuxer cache on disk under the platform cache directory (`yaai.os/playback`), reading ahead to the end and keeping played data. Budget the cache from the free space at that directory minus a 2 GiB reserve, split evenly between forward and played data so the total never exceeds the budget. When the free space cannot be read, keep the libmpv default memory cache rather than guess a disk budget. Sample the demuxer cache end with the other transport values so the controls show it.
- Accept only a canonical HTTPS YouTube watch URL with an eleven-character video ID. Pass arguments directly, disable user mpv configuration and playlists, and never pass OAuth tokens or client secrets to the player. OAuth authorizes the library only; private, age-restricted or provider-blocked streams may fail.
- Map OK/Enter to pause/resume, Left/Right to seek, Up/Down to volume and Back/Escape to quit playback. Disable player text overlays and automatic subtitle loading for this POC; subtitles are never burned into the picture.
- Own one native player at a time. Wait off the UI thread, release its render context before destroying the player on cancellation, app closure, wait failure or the bounded session deadline (24 hours). Keep subprocess diagnostics out of logs because they may contain signed URLs. Missing dependencies and unsuccessful playback are recoverable screen results.
- Playback preserves page data, thumbnails and selected-row focus. On normal exit return to Ready; on failure retain the list and offer retry by reactivating the title. Closing the library cancels active playback and joins the worker.
- Back received by the library while playback is active cancels only that playback and returns to the retained page. This cancellation scope is separate from session shutdown, without changing native window focus.

### Community services

- The native player and branding worker use [[specs/youtube-source.spec#Community services]] for requests, selection and per-session skip decisions. The desktop player owns confirmed progress and performs the resulting seeks.
- Accepted coupling: the public DeArrow branding and thumbnail APIs, the SponsorBlock skip-segment API, their hash-prefix lookups and response fields, and bundled libmpv's playback position, duration and seek commands.
- Implements the DeArrow and SponsorBlock behaviours of [[screens/youtube-home.screen]]. Both are credential-free: send no cookies, authorization headers or account data, follow no redirects, verify certificates, and allow only HTTPS on `sponsor.ajay.app` and `dearrow-thumb.ajay.app` without ports or user information. Bound each request to 5 seconds, abort it on cancellation, and cap bodies at 1 MiB for JSON and 2 MiB for images.
- Look up branding and segments by the first four hexadecimal characters of the video ID's SHA-256, then select the selected video's entry locally, so these lookups do not name the video. A community thumbnail request names the video and timestamp, and is made only for a thumbnail that branding selected.
- Branding offers the first community title and the first community thumbnail that are locked or not voted below zero. Remove the `>` formatting markers, collapse whitespace, and drop empty or control-character titles. A missing entry or a not-found response is an empty branding; the screen keeps the original title and thumbnail for any part that is absent or failed.
- Thumbnail bytes are returned only for a successful response with an image content type.
- When SponsorBlock is enabled, fetch `sponsor` segments with the `skip` action in parallel with player start. Skip each segment of at least one second once per session by seeking to its end when the confirmed position is inside it, unless the segment's recorded video duration differs from the player's by more than two seconds. A failed or cancelled lookup leaves the video playing without skips.

Report confirmed native playback positions to the signed-in account while the video plays.

### Sample library

- When launched explicitly with sample-library arguments, open Vision with the first item focused. Back restores the category alongside the mode setting. Route keyboard arrows, Enter and Escape through the same message dispatcher as control activation.
- Use the active theme's component projection and the catalogue for visible text. Changing locale or mode refreshes visible content.
- Retain separate cached collection and focus entities. A focus move within the viewport updates its decoration. Materialise the visible subset of the 10,000-title fixture.
- Scale the base type, controls and viewport together on TV-sized displays. At 720p, 1080p and 2160p, the default layout shows 12 titles. At 800 × 480 it shows seven.
- On a narrow portrait window, give the collection and settings the full safe width, place settings below the list, and reserve space for a wrapped language label, status and task actions. Retain the language action’s six-button route after reflow.
- Bind cursor feedback at the native control hit target. Buttons and actionable options show a pointing hand, editable text controls use the text cursor, and unavailable controls expose their disabled state and suppress activation. Library options are unavailable while a save or cancellation is settling (INV-UI-008).
- Submit selection commands to the command runner and return each terminal result to its issuing screen.
- With `YAAI_BENCH_TRACE=1`, report cumulative render counts and the current visible row, logical item and live element counts to standard error outside render.

## Covers

- `apps/native/`
- `packages/ui-gpui/`

## References

- [SmartTube](https://github.com/yuliskov/SmartTube)
- [MediaServiceCore](https://github.com/yuliskov/MediaServiceCore)
- [mpv manual](https://mpv.io/manual/stable/)
- [yt-dlp EJS](https://github.com/yt-dlp/yt-dlp/wiki/EJS)
