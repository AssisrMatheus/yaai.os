# T-127: Limit NASA backgrounds and fill the TV

- Goal: G1
- Agent: Codex main
- Oracle: Gradle testDebugUnitTest, lintDebug, emulator screen transitions and independent diff review.
- Attempts: 1/3
- Depends on: none
- Children: none

## Objective

Restore the former lake setup placements plus Settings and profile selection.

## Done when

- [x] Only those views and the saver run photos. Preserve contrast and reduced motion.
- [x] Every move and still covers the display without borders or upscaling.
- [x] Prefer varied astronomy subjects, fetch reviewed images from NASA at runtime without people, interiors or labs and screen out embedded bars.

## Notes / evidence

TV Android sources and TV Home and screensaver docs. See work/t127.

## Questions

None.

## Attempt log

2026-12-16 Codex attempt 1. Traced setup_lake at 415ea575^ to ServiceSetup. Scope rendering by view lifetime and bound all motion to the available crop.

Reviewed 149 NASA previews. Selected 53 astronomy IDs, confirmed all via live NASA image search. No assets served locally. Gradle testDebugUnitTest (186), assembleDebug, assembleDebugAndroidTest, lintDebug (0 errors, 65 warnings), screensaver instrumentation, source git diff --check and bin/doc-links check passed. Android TV 36 emulator captures in work/t127/final-*.png show setup, Apps, Settings, profile picker, edge-to-edge preview and wake to Preview now. Idle Apps rendered one frame during the final sample. No Shield test. Private debug target 20,707,780 KiB retained.
Self-review BP-STATE-013, BP-MOTION-010/013, BP-ASSET-003/004, BP-A11Y-006/023 and BP-TEST-005. Fixed insufficient motion headroom and embedded bars. Zero open findings.
Independent Codex validator PASS against 8fdf1ed3. Confirmed API set, tests, captures and profile placement by inspection. Main verified final picker on emulator afterwards.

Archive preserves the three original Markdown hard breaks flagged by git diff --check in the historical Home page.
