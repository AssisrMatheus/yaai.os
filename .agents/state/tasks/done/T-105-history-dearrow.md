# T-105: Explain original thumbnails in Shield History

- Goal: G3
- Agent: Codex orchestrator
- Oracle: Match the first six History cards by image and duration. Check each video in its own four-digit SHA-256 branding bucket. Compare the visible title and provider title.
- Attempts: 1/3
- Depends on: none
- Children: none

## Objective

Explain why the owner's History screenshot still shows creator artwork with DeArrow on.

## Done when

- [x] Account for all six thumbnails and verify title handling in the same grid.
- [x] Distinguish SmartTube's fallback from community selection.

## Notes / evidence

Device verification and records only. See docs/screens/youtube-home.screen.md and docs/specs/youtube-source.spec.md. No playback or profile edits.

## Attempt log

2026-12-13 Codex attempt 1 at 42cf01c. See work/dearrow102/history.png, originals.jpg, titles.txt and JSON files by ID in display order uFzlVu2_b4M XJ351LOvpf0 x7awwTv9NDA CdBo8y21bq8 LXgQ-MV7vAk MSzHpFdmc84. No matching entry for cards 1, 3, 5. Empty thumbnail lists for 2, 4, 6. The second card uses the submitted router title. SmartTube ClickbaitRemover.java can use hq2.jpg when no replacement is provided. middle.jpg demonstrates the option separately. Private target/debug 18493860 KiB, below threshold.

### Validation 2026-12-13, Codex Astra, attempt 1, PASS

Independent review matched the six originals and checked hash buckets 4b44, 16ee, 8237, 103d, 1a41 and 4d4d. Only the router had a replacement title. Confirmed optional SmartTube fallback. Closed for this snapshot.
