# T-051: Vision production theme

- Goal: G3
- Agent: orchestrator
- Oracle: owner brief in work/vision/brief.md, production renderer and household Shield
- Attempts: 0/3
- Depends on: T-052 for design decisions
- Children: T-052, T-053, T-054, T-055, T-061, T-062, T-063, T-064, T-065

## Objective

Replace the production theme throughout the TV OS. Preserve data, signing, Home and recovery.

## Done when

- [ ] Research, screen flows, typed foundations, Nucleo, native gallery and rendering documented and reviewed
- [ ] All destinations migrated including music, settings, search, launcher, onboarding and recovery
- [x] Video and audio clocks update independently and Down opens contextual content
- [ ] Scale, material, motion, offline, input, profile, playback and lifecycle matrix verified
- [ ] Shield cold and warm measurements, glass comparisons, captures, reviews and delivery complete

## Notes / evidence

Orchestrator owns product, docs, device and sessions. T-003 retains prior evidence. Base abe2fa5.

## Questions

None.

## Attempt log

Baseline capture work/vision/baseline.png. Research pending.
Owner addition: measure copy density and set per-surface limits for eyebrows, metadata, hints and help. Commit in small increments.

Landscape TV and tablet evidence takes priority. Apple TV and Apple Music on TV govern playback and Nucleo selection.
Baseline hardware household e6c4d86 matched installed bytes. am start -S -W, profile OK, mixed feed.
TotalTime 802 ms, 10/64 janky, frame p95 65 ms, GPU p95 4 ms. Subsequent framestats including Down and Right
in work/vision/pre.frames show traversal to draw intervals of 23.4 and 30.2 ms. No provider attribution yet.
Captures cold-pre1, cold-pre2, focus-pre, youtube-pre-retry in work/vision. Blank first YouTube frame retried.
Independent design critique, Neon medium, 04fae82a-af38-4381-8f96-cca7418b945d. Initial Shield evidence d9f985a.
1d8fddb + fe1f3b7 household 58078d88 installed after certificate match. cold2 660ms, 13/55 janky,
p95 93ms GPU 14ms, higher than pre. down2 active Home mark, yt2 full frame, play2 at 0,
context2 bottom sheet, back2 at 12s, exit2 restores focused video. Work continues.
59da337 checkpoint in .agents/state/handoff/2026-12-12-vision.md. Next compare nref with down2 and yt2 and implement the discovery transition.

Owner update preserved verbatim at work/vision/brief.md:1966, following the full journey and component addenda.
SHA-256 of appended message with final LF is 531b0530754548eff5bd6c97b24c6f683af96a38bbc29ac9e535c5ceddc8ab34.
Both briefs govern acceptance. See .agents/state/handoff/2026-12-12-vision.md for the open comparison matrix.
Owner addition. YouTube seek bar displays colored bands for skipped parts as in SmartTube. Preserve opt-in and ignore different cuts.
Revision 37. See handoff/2026-12-12-vision.md for independent acceptances, household digest, captures and remaining performance work.

Revision 59. See handoff for the retained single recording, memory plus cache frontier, SD stalls, timed outage and installed household evidence. Private target/debug 21,020,220 KiB before cleanup, inspected clean59.log only disposable dev paths, cargo clean --profile dev removed 45,205 files, 0 KiB afterwards. No release builds or captures removed.
