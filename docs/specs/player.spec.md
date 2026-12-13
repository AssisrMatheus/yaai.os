---
description: Native player negotiation, text delivery, controls and hardware verification baseline.
tags: [specs, player]
---

# Player

## Rules

Baseline decided 2026-12-01.

The native player owns the video surface. GPUI draws theme-owned controls on a transparent layer above it, and the OS composites both. Input and focus belong to controls. Apple TV uses AVKit controls and the same Rust state. Showing controls or text must preserve the display signal and audio passthrough on capable devices. The source adapter must never request subtitle burn-in.

The source adapter resolves the requested media to a native endpoint and describes its delivered container, video codec, dynamic range or Dolby Vision profile, and audio tracks. Its candidate declares whether upstream processing burns subtitles into video. Reject burn-in before inspecting the initial selection, including Off. Only a validated plan can cross the player-control open boundary. See [[invariants/playback.invariants]] and [[adr/0021-service-stream-references.adr]].

Offer text tracks in source order. Hide bitmap tracks and refuse explicit selection of one. The native player renders selected text on its own playback surface. Off disables that track. A source can offer a native embedded text track, a separate text endpoint, or a local media server's extraction or conversion of embedded text into an accepted SRT or WebVTT resource. The adapter supplies the resulting endpoint and format. Overlapping cues are valid. The UI receives identifiers and descriptions. Bitmap fallback, OCR and burn-in are excluded.

Playback commands express play/pause intent, absolute seek, audio selection and subtitle selection or Off. Resolve track IDs against the opened stream before dispatch. Engine events supply position, the buffered end, buffering, active tracks, output format, end and failure. A screen folds these into TEA state.

The engine buffers the whole media to disk, reading ahead to the end and keeping what has played, within a budget taken from the free space at the cache location after a reserve. The buffered end is the media time up to which data is held contiguously from the current position. See [[invariants/playback.invariants]]. A theme owns controls and focus. Source format and successful decode cannot certify HDMI output. Display and receiver observations can arrive independently and remain unknown until reported.

### Hardware verification plan

Every row below is a target. Headless tests exercise negotiation and state only. No hardware combination has a verified result.

| Input fixture                                                 | Observation required on capable hardware                                                                               |
| ------------------------------------------------------------- | ---------------------------------------------------------------------------------------------------------------------- |
| HEVC HDR10 and HDR10+                                         | Record static HDR10 or HDR10+ dynamic mode at the display for each clip.                                               |
| Dolby Vision profile 5 in MP4                                 | Confirm Dolby Vision at the display and correct colours.                                                               |
| Dolby Vision profile 7 in MKV                                 | Record native profile, conversion to 8.1, HDR10 fallback, or failure separately.                                       |
| Dolby Vision profile 8.1 in MP4 and MKV                       | Test both containers and record Dolby Vision or the observed fallback.                                                 |
| AAC or multichannel PCM                                       | Record receiver PCM mode and channel count.                                                                            |
| AC-3, E-AC-3 with Atmos, TrueHD with Atmos, DTS and DTS-HD MA | Record requested bitstream and actual receiver codec, channels and object-audio indication. Record decoded PCM as PCM. |

For each target record fixture, shell/OS, engine version, decoder, display, receiver, HDMI route and settings. Replay the same segment with subtitles Off and selected text, each with controls hidden and visible. Seek, pause/resume, switch audio, then turn text off. Capture receiver and display readings at each transition. A changed signal, black picture, missing text, loss of audio or unavailable reading is an explicit result. Exercise Media3 on SurfaceView for Android and Android TV, AVPlayerLayer for iPhone, iPad and macOS, AVPlayer with AVKit on Apple TV, and LibVLC on Linux and Windows. Verify each desktop configuration individually.

### Decisions from client evidence

Moonfin's native desktop window preserves an HDR path its texture route can lose. Swiftfin uses an app overlay on a Dolby Vision path, while Silo Apple can expose bitmap cues. This baseline gives the native player ownership of picture and text so themes can change controls independently. A local server can prepare a separate text resource when embedded text is unsuitable. That operation leaves the video signal available for direct playback. Device-dependent decoding and profile conversion in the surveyed clients require independent sink observations. See [[research/video-playback]].

### Remote transport

Hosts translate native inputs to semantic actions. Once playback has started, Back hides a visible overlay and keeps playing; it exits only when no overlay is shown. Back exits during startup and after failure. Activate toggles playback or retries after failure. Relative seeks move five seconds and clamp to the known duration. A missing duration reveals the controls without committing a seek.

Options reveals the direct controls without toggling playback. Each track or rate control opens its own chooser. Offer 0.75×, 1×, 1.25×, 1.5× and 1.75× for recordings. Live sessions omit rate adjustment. Failure leaves only recovery and exit available.

### Timed lyrics

Provider lines with absolute media times enter the same lookup as parsed LRC. Preserve the supplied text and its UTF-8 word boundaries without interpreting markup a second time. Reject oversized collections. Ignore invalid word timing for that line and retain its plain text. A word end can leave a gap.

Parse a complete UTF-8 LRC file up to 1 MiB, with at most 16,384 line starts. Exceeding either limit rejects the file. Skip metadata, untimed text and malformed rows. Missing or entirely unusable lyrics have no active line. Accept a leading byte order mark and CRLF. The last valid `[offset:+250]` style tag applies globally in signed 32-bit milliseconds. Positive values advance the lyrics and negative values delay them.

Each leading `[mm:ss.xx]` gives a start. Minutes are unsigned, seconds have two digits below 60 and the optional decimal fraction has one to three digits. Sort starts by time, with the last row winning ties. A timed blank clears the line. Repeated starts share text and replay the same word timing.

Enhanced LRC uses strictly increasing absolute `<mm:ss.xx>` boundaries from the first start onward. Text before the first marker begins at the line start. A trailing marker ends highlighting. Keep internal spacing and Unicode intact and identify the active word by its trimmed UTF-8 byte range in the displayed line. Plain lines have no word timing.

Look up any playback position by binary search without allocating or tracking earlier seeks. Intervals include their start and exclude the next boundary. The next line and known media duration both cap word intervals. Return elapsed fractions for the line and active word when their ends are known. With no end, keep the last selection and leave its fraction absent.

### Styled dialogue

When a converted video needs a separate ASS or SSA track, stream the original through the portable parser and produce a WebVTT fallback. Preserve overlapping dialogue and line breaks, escape source markup, omit drawings, and collapse adjacent or overlapping repetitions with identical rendered text and style. Retain bold, italic, underline and up to 16 opaque foreground colors as generated cue classes. Use default color for other runs. Count generated markup toward the retained dialogue budget. Never interpolate source markup, names or font data into CSS. Bound input to 64 MiB, a single record to 64 KiB, retained dialogue to 4 MiB and 65,536 events, and output to 8 MiB. Drop oversized individual records, reject malformed encoding or an exhausted document budget. Direct playback retains embedded styling.

Native players keep ownership of subtitle timing, placement and text rendering. Portable Rust styling parses ASS and SSA header styles and inline override blocks into UTF-16 half-open runs for Android and Swift text spans without bitmap output or vector drawings. See [[invariants/playback.invariants]].

Accept an optional header and a sample containing either a complete ASS/SSA file or one or more `Dialogue:` lines with an optional `Format:` line, including Matroska's eleven-column layout (`Start, End, ReadOrder, Layer, Style, Name, MarginL, MarginR, MarginV, Effect, Text`). Strip leading UTF-8 BOMs, accept LF and CRLF, match section headers, prefixes, column names and style names ASCII case-insensitively (ignoring one optional leading `*` on style names), and preserve commas inside the trailing `Text` column. Only `Dialogue:` lines in the sample emit output; `Comment:` lines and header dialogue lines emit nothing.

For players that match native cues, also expose the optional original event start and end in milliseconds, the original text field and an explicit absence of speech for drawing-only lines. Exclude fields longer than 16 KiB from that mapping to avoid replacing native speech with a truncated version.

Keep the original line style size separate from any leading inline size override. Parse `[V4+ Styles]` and `[V4 Styles]` definitions for font name, positive integer or rounded ASS font size, primary colour (converting ASS inverted-alpha `&HAABBGGRR` or SSA decimal/alpha into straight `0xAARRGGBB`), bold, italic, underline and strike-out. Apply inline overrides `\fn`, `\fs`, `\c`, `\1c`, `\alpha`, `\1a`, `\b` (supporting bold weights `>= 550`), `\i`, `\u`, `\s`, `\r` (reset to line style) and `\r<style>` (reset to named style). Empty override arguments reset that property to the active style. Preserve alpha across `\c`/`\1c` and preserve RGB across `\alpha`/`\1a` (defaulting to white RGB when only alpha is set).

Decode centisecond karaoke tags (`\k`, `\K`, `\kf`, `\ko`, plus `\kt` clock jumps) into half-open millisecond intervals relative to the line start, advancing across silent leading or intermediate tags. Translate `\N` to `\n`, `\h` to `\u{00A0}`, and `\n` to `\n` under `WrapStyle: 2` or `' '` otherwise. Suppress all text emitted in vector drawing mode (`\p<n>` with `n > 0`, cleared by `\p0` or `\r`), and safely ignore unsupported tags and parenthesised transforms such as `\t(...)` without leaking inner tags. Emit non-empty UTF-16 runs carrying at least one active attribute, coalescing adjacent runs with identical attributes and dropping empty or drawing-only lines.

Enforce bounded budgets on untrusted input: reject headers or samples above 1 MiB, cap parsed styles (512), emitted lines (4,096), line text bytes (16 KiB), runs per line (256), typography overrides per line (512, continuing to suppress drawings beyond this limit) and font names (128 bytes), and process malformed syntax in linear time without panicking.

### Matroska sync sample

Assemble a minimal in-memory Matroska video clip from one exact video `TrackEntry` payload, its matching track number and a prefix of one `Cluster` starting at the `Cluster` element ID, without decoding or I/O. Accept at most 256 KiB for the track entry and 8 MiB for the cluster prefix.

Validate every child element inside the `TrackEntry` payload to its exact end with known EBML sizes. Require a single non-zero `TrackNumber` matching the requested number, `TrackType` equal to video (`1`) and a video `CodecID` (such as AVC, HEVC or VP9), preserving the original `TrackEntry` payload bytes verbatim including codec initialization and colour metadata. Reject non-video tracks, `Audio` track elements, missing or mismatched fields, duplicate required fields and tracks carrying `ContentEncryption` or a non-compression `ContentEncodingType`.

Scan the `Cluster` from its header within the narrower of the provided prefix and any known cluster size, stopping on sibling top-level elements when the cluster size is unknown and rejecting child elements that exceed a known cluster bound. Select the first complete `SimpleBlock` for the requested track that is marked keyframe, visible, unlaced and non-empty, ignoring other tracks, non-keyframe blocks and non-block cluster children. Accept a cluster truncated after that first complete eligible block; reject malformed EBML, invalid bounds or clusters with no complete eligible sample.

Emit an EBML header (`matroska`, version 4, read version 2) and a finite `Segment` containing `Info` with a 1 ms `TimestampScale` (`1_000_000` ns), `MuxingApp` and `WritingApp`, `Tracks` wrapping the original `TrackEntry` payload, and one `Cluster` with `Timestamp` rebased to `0` and one `SimpleBlock` for the track number with relative timestamp `0`, keyframe-only flags (`0x80`) and the original sample bytes preserved verbatim.

## Covers

- `packages/player/`

## References

- [Android HDR playback and surface requirements](https://developer.android.com/media/grow/hdr-playback)
- [Media3 sample, container and subtitle formats](https://developer.android.com/media/media3/exoplayer/supported-formats)
- [Apple HLS example streams](https://developer.apple.com/streaming/examples/)
- [LibVLC native playback API](https://www.videolan.org/vlc/libvlc.html)
- [Swiftfin player differences](https://github.com/jellyfin/Swiftfin/blob/f73445de9be2/Documentation/players.md)
- [Moonfin native HDR overlay](https://github.com/Moonfin-Client/Moonfin-Core/blob/b01c2501e82a/windows/runner/hdr_overlay_window.cpp)
