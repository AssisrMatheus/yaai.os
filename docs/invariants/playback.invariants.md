---
description: Owner decisions governing playback.
tags: [invariants]
---

# playback invariants

## INV-PLAYBACK-001: Subtitles stay separate from the picture

Active · Decided: 2026-12-01, owner

Never request or accept subtitle burn-in. Offer text tracks rendered by the native player. Exclude image-based tracks, bitmap rendering and OCR.

## INV-PLAYBACK-002: Buffer the whole media

Active · Decided: 2026-12-04, owner

Every playback buffers the whole media, from start to end, whatever its kind or source: video, music, `YouTube`, a local media server or any other. Read ahead to the end and keep what has played, within the free disk space at the cache location, leaving room for the rest of the system. When the media cannot fit, buffer as much as fits. The progress bar shows how far the buffer reaches.
