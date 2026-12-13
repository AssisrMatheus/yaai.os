# T-065: Vision carousel edges

- Goal: G3
- Agent: Codex orchestrator
- Oracle: Scroll a long row both ways, press Back mid-row and re-enter on Android TV 36 then Shield with Elgato
- Attempts: 2/3
- Depends on: none
- Children: none

## Objective

Show previous artwork at the TV edge and clip the carousel behind the returning sidebar.

## Done when

- [x] Whole focus, partial neighbours on both sides, unchanged start, no overlap during Back or after it, restored card on re-entry
- [x] Applicable regression checks and docs are current

## Notes / evidence

- Write scope and exclusions: Android shelves and tests only.
- Governing references: tv-home, youtube-home, Vision collection navigation.
- Evidence and artifact locations: work/vision/t65.

## Questions

## Attempt log

2026-12-12 attempt 1, Codex 3b90787. Emulator edge geometry, reduced motion and Back passed. Shield sh-againWait exposed artwork eviction on re-entry before measurement. See work/vision/t65.

2026-12-12 attempt 2, Codex ee52139. Retain both possible visible ranges before measurement. Test visible artwork ownership as well as focus and clipping. See second.log, secondReduced.log and secondBuild.log.

### Validation 2026-12-12, Claude Opus 5.5, attempt 2, PASS

Reviewed 7e95981..ee52139. Emulator and Elgato show a whole card, symmetric previews, sidebar clipping during Back and restored artwork and focus. Hardware proves clipping. Follow-up evidence for build identity, scrolling left and final workspace checks in handoff/2026-12-12-vision-edges.md.
