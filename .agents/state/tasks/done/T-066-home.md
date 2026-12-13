# T-066: Keep rapid Down and Right responsive across Home page arrivals without flicker

- Goal: G3
- Agent: TV implementation
- Oracle: Scoped unit tests and TV remote walkthrough of objective
- Attempts: 1/3
- Depends on: none
- Children: none

## Objective

Keep rapid Down and Right responsive across Home page arrivals without flicker.

## Done when

- [x] Keep rapid Down and Right responsive across Home page arrivals without flicker
- [x] Applicable regression checks and docs are current

## Notes / evidence

- Write scope and exclusions: HomeActivity feed delivery and pagination, BrowseShelves, related TV tests. Orchestrator handles screen docs and device.
- Governing references: INV-UI-006, docs/screens/tv-home.screen.md#for-you.
- Evidence and artifact locations: work/t69/ and handoff/2026-12-12-unified-library.md

## Questions

Append dated questions, options, recommendations and answers.

## Attempt log

2026-12-12 attempt 1, implementation, Codex Astra. Extend existing rows in bounded frames and recheck pending edge demand. Reuse the focused view because rebuilding all accumulated cards on every page invalidates focus, artwork and scroll offsets.

Changed HomeActivity.kt, BrowseShelves.kt, BrowseShelvesTest.kt, BrowseCheck.kt and DialogueCheck.kt. The Android test exercises out-of-order continuations, repeated Right past the current end, retained focus and a 600 px horizontal offset, stable provider indices, a split grid row and disposal. The first fixture used unspecified margins (Android's INT_MIN) and measured the strip at zero width. Corrected the fixture to set explicit bounds and margins, retaining a strict offset assertion.

Ran `gradle -p apps/tv assembleDebugAndroidTest testDebugUnitTest --tests os.yaai.tv.BrowseShelvesTest -x stageRust` successfully. Reinstalled the test APK on yaai_spike_tv emulator-5554 and ran `adb -s emulator-5554 shell am instrument -w -e check browse os.yaai.tv.test/os.yaai.tv.DialogueCheck`, browse=passed. Logs under work/vision/t66/{gradle,device}.log. Scope expanded by orchestrator for this exclusive check, then emulator released. No live feed or release frame-time measurement. Changes review (BP-STATE-005/025, BP-PERF-013/016, BP-NAV-012/013, BP-MOTION-006, BP-TEST-005/007) fixed a missed request after failed background reads and early continuation of split grid shelves. Final isolated Kotlin compile and JUnitCore BrowseShelvesTest: 7 passed (work/vision/t66/kotlin.log), git diff --check and bin/doc-links check passed. Orchestrator owns integrated build, screen Covers and remaining device validation.

2026-12-12 independent Codex GPT-6 validation. Attempt 1 PASS. Emulator retained the strip during pagination. Shield finalKeys.gfx p95 38 ms, 11 of 45 frames janky.
Combined Rust cleanup at handoff measured 21007272 KiB before and 0 KiB after dev cleanup.
