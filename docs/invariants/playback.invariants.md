---
description: Owner decisions governing playback.
tags: [invariants]
---

# playback invariants

## INV-PLAYBACK-001: Subtitles stay separate from the picture

Active · Decided: 2026-12-01, owner

Never request or accept subtitle burn-in. Offer text tracks rendered by the native player. Exclude image-based tracks, bitmap rendering and OCR.
