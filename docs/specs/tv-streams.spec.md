---
description: Select a compatible native TV stream from one requested YouTube extraction.
tags: [specs, playback, sources]
---

# TV stream selection

The TV worker supplies one authorised, ad-free YouTube extraction bound to the requested video.
Keep this separate from account metadata in [[specs/youtube-source.spec]] and follow [[adr/0021-service-stream-references.adr]].

## Rules

### Public recording request

Use the public player’s user agent consistently for resolution and direct media reads. Keep this value in the Rust adapter. Supply it to the native transport with the stream plan. Never attach an account header to a public recording.

On explicit playback, the worker fetches the public watch page and uses its transient visitor context with the provider's VISIONOS 1.02 player protocol. Use bounded, verified HTTPS with no account headers, saved cookies, redirects, player script execution or provider code. Never return or store the visitor context. Keep this separate from the signed TV tracking response. Require OK, the exact video ID and direct unencrypted formats. Reject ads, DRM, unsupported live responses and access restrictions. Normalize MIME codecs, resolution, original audio and dynamic range into the selector's format fields. Only the worker hands approved URLs to the native engine.

### Live broadcasts

For a matched, currently live video require a public HTTPS Google Video HLS manifest under the approved manifest path. Reject upcoming broadcasts, ads, DRM, direct-only live responses and unsupported hosts. Leave the original master URL intact so the native HLS parser can resolve separate audio groups. Restrict the TV master to declared SDR AVC with AAC, up to 1080p60. The native player adapts between eligible variants, with an optional viewer override. Omit recording captions, start offsets and sponsor actions on live timelines.

### Recording captions

During playback resolution, discover separate text tracks from the matched public recording response, independently of stream selection. Retain the provider's order, stable track ID, language, label and automatic speech recognition flag. Skip unsupported or unsafe rows and withhold ambiguous IDs. An absent or invalid inventory must not prevent playback. On TV reuse the recording response and retain only the current recording’s inventory on the serial resolver. Fetch bytes only after explicit selection. Limit discovery to 256 rows. Never persist or expose the signed addresses to the interface or diagnostics.

Accept only the exact HTTPS endpoint `www.youtube.com/api/timedtext` with one matching video ID and source language. Reject translated tracks, conflicting kinds, duplicate query fields and keys outside lowercase ASCII letters, digits and underscores. Request only WebVTT and retain all other signed parameters. Recheck the current video before fetching a selected track through the same anonymous transport and five-second, 8 MiB limits. Require UTF-8 with a WebVTT header and no NUL. Give the native text decoder the original bytes, including cue positioning, styles, markup and overlaps, per INV-PLAYBACK-001.

### Recording quality choices

When resolving a public recording with alternative native video qualities, reuse the same matched public player response with no additional network requests. Return the default presentation, optional recording captions and descending distinct eligible video heights for recordings, including the default presentation's height. Select each height's presentation in the same shared ranking pass by applying the input and selection rules below restricted to that height, retaining eligible paired audio, rejecting unsafe or incompatible rows and preserving the first row on exact ties. Leave quality choices empty for live broadcasts and keep existing stream resolution interfaces unchanged. Never expose signed endpoints in errors or debug output.

### Input

- Parse up to 8 MiB of normalized format JSON. Request the identity, collection markers, live status, exclusion flags and formats only. Omit unrelated metadata, including storyboard and caption inventories outside the formats array. Inspect only a single video's `formats` array. Ignore top-level download choices, related results, embedded players, headers and cookies.
- Reject advertised ads, DRM (including uncertain DRM), subtitle burn-in and upcoming broadcasts. Apply the same exclusions per format, dropping ineligible rows. Reject a shared DASH manifest if any of its rows carries such a marker because the player can switch representations. Metadata alone cannot certify that media is ad-free. The caller must enforce INV-PRODUCT-001 before opening it.
- Only allow HTTPS Google Video subdomains with ordinary ASCII DNS labels, no explicit port, credentials, whitespace, controls, backslash or fragment. Accept direct `/videoplayback` media and HLS or DASH paths under `/api/manifest/`. Never log signed URLs, input or parsing details. The native transport must also restrict redirects and nested requests.
- Check the original path and up to two layers of percent encoding for dot segments, controls and backslashes. Reject malformed or deeper escapes. An encoded slash inside a signed value such as `video%2Fmp2t` is valid. Pass the untouched URL to the native worker.

### Selection

- Require SDR AVC (up to 1920 × 1080) or VP9 profile 0 (up to 3840 × 2160), at most 60 fps when given. Accept AAC or Opus audio. Use explicit codec metadata. Skip damaged, AI-upscaled or missing-token formats. Never play a lone adaptive video track.
- Accept short and extended 8-bit profile 0 VP9 labels. Require all five optional colour fields together for the extended form, with SDR transfer and 4:2:0 chroma.
- Prefer direct HTTPS video and audio for recordings. Pair video-only with audio-only formats, or use a combined format. For live media use only manifests. HLS opens the selected combined variant. DASH opens the manifest when both eligible tracks belong to that manifest.
- Rank complete choices by direct delivery, original audio, video height, frame rate, video bitrate and audio bitrate. Prefer unmodified audio over dynamic range compression at equal language priority. Preserve the first row on exact ties.
- Rank descriptive audio (including language preference −10) and dubbed audio below ordinary tracks even if their notes also say original. Keep them as fallbacks.
- Validate the selected video with [[specs/player.spec]] and subtitles off. Wrap a separate audio endpoint in the native locator too. Return the original signed endpoint strings to the native worker only. Report malformed input separately from an unavailable presentation.

### Accepted couplings

- The public player's `playerCaptionsTracklistRenderer.captionTracks` supplies `vssId`, language, optional `asr` kind and a signed timed-text endpoint. The worker requests `fmt=vtt` as supported by the provider's caption model.
- SmartTube checks decoder capabilities and distinguishes live manifests from direct tracks. The TV adapter uses yt-dlp format fields, including `language_preference` 10 for the original track and 5 for the default. The codec and resolution ceilings are conservative selection policy for the Shield. Actual output requires device verification.

## Covers

- `packages/youtube-source/src/streams/public/`
- `packages/youtube-source/src/streams/public.rs`

- `packages/youtube-source/src/streams.rs`
