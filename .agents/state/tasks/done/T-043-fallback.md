# T-043: Plex playback fallback

- Goal: G3
- Agent: research
- Oracle: compare actual vendor source and TV adapter with INV-PLAYBACK-001 and INV-PLAYBACK-002
- Attempts: 1/3
- Depends on: none
- Children: none

## Objective

Identify the smallest maintainable, supported, authenticated same-origin server route for original video remux, selective audio conversion and last-resort video conversion for Plex. Preserve text-only tracks, no burn-in, direct first, progress and cancellation. Determine precise constraints and safe fallback order.

## Done when

- [x] Source citations, parameters and error cases, timeline/cleanup and validation strategy delivered. Parent writes log.
- [x] Read only. No network, secrets, device, browser, edits or commits.

## Attempt 1

Opus 5.5 Moonfin b01c250 plex_playback_api.dart 308–365,403,493 and Rivulet de00a5e PlexNetworkManager.swift 2002–2218. GET /video/:/transcode/universal/decision then start.m3u8 same path, session, part and profile settings, percent20 for spaces, subtitles=none. No PUT changing user subtitle selection. Require explicit validated part and stream decisions excluding burn-in. DirectStream=1, directStreamAudio=1 then audio only then last resort directStream=0. Header auth throughout, refuse embedded tokens. GET stop?session=. Open live check child playlist authentication, no burn guarantee, separate text and buffer.

### Research acceptance 2026-12-12, parent, PASS

Checked the upstream paths and session requirements above. Scope was read-only research. Device and server verification remains in T-003.
