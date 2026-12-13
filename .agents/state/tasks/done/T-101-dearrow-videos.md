# T-101: DeArrow in Videos

- Goal: G3
- Agent: Codex orchestrator
- Oracle: Inspect Shield HDMI during signed-in Videos browsing. Compare original and replacement on the same card, retaining duration and shelf context.
- Attempts: 1/3
- Depends on: none
- Children: none

## Objective

Check the actual YouTube tab separately from T-100 search.

## Done when

- [x] Confirm a community title and frame on Videos recommendations.
- [x] Leave DeArrow enabled and preserve playback and account state.

## Notes / evidence

Scope is device verification only. See docs/screens/youtube-home.screen.md and docs/screens/tv-home.screen.md. Captures in work/dearrow101/.

## Attempt log

2026-12-13 Codex attempt 1 on b522ea9. Shield, Videos > Home, D-pad down through recommendations.
next.mp4 at 2.05s and 6s shows both replacements on the focused 1:44:11 Action games card. original.png, replaced.png and match.png extracted from that clip. load.mp4 shows another frame replacement on the 15:41 card. No settings, playback or account changes. Private target/debug 20667056 KiB, below threshold.

### Validation 2026-12-13, Codex Astra, attempt 1, PASS

Independent FFmpeg RGB comparison matched the saved frames byte for byte. Videos remained selected and the focused card retained its duration while the title and artwork changed. No playback, account or settings changes observed. Closed for visible cards. Android content description still contained the provider title.
