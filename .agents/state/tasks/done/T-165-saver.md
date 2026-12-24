# T-165: Keep the screensaver running indefinitely until viewer input

- Goal: G1
- Agent: TV implementation, Codex GPT-6.3 Astra
- Oracle: `gradle -p apps/tv -PtvPublication=true testDebugUnitTest` passes. In Preview, verify ongoing rotation after five minutes and wake with one key. After Android restarts Home during an active saver, wake to normal profile selection.
- Attempts: 1/3
- Depends on: none
- Children: none

## Objective

Keep the screensaver running indefinitely until viewer input.

## Done when

- [x] Keep the screensaver running indefinitely until viewer input
- [x] Applicable regression checks and docs are current

## Notes / evidence

- Write scope and exclusions: TV saver lifecycle, photo sizing, saver tests and screen contract. Main owns queue integration, Gradle and deployment.
- Governing references: docs/screens/tv-screensaver.screen.md and docs/screens/tv-home.screen.md
- Evidence and artifact locations: work/t168/before.log, exit, gradle.log and build.log

## Questions

None.

## Attempt log

2026-12-23 to 24, attempt 1, Codex GPT-6.3 Astra. Shield logged foreground SIGKILL at 23:27:16, low memory and two Home launches in the same second. The process restarted without a saved activity. Android reported a five-minute screen timeout, 3840 × 2160 physical output and a 1920 × 1080 interface.

Updated the saver contract and archived the prior lifecycle. OrbitPhotos checks source quality against physical output and sizes the decoded bitmap for the canvas and pan. Screensaver requests screen-on for its visible view only. HomeActivity uses the current boot number to recover the saver before opening the profile dialog, without selecting a viewer or resuming media. The normal dismissal path clears the marker. Added ScreensaverTest and DialogueCheck coverage.

`git diff --check` and `bin/doc-links check` passed. Initial shared Gradle pass caught incomplete queue symbols, then the Kotlin compiler ran out of heap. Main coordinates the integrated retry. Self-review fixed handling of duplicate Home launches and deferred profile entry on focus loss. No open findings against BP-STATE-013, BP-ASSET-003/004, BP-PERF-015, BP-NAV-012, BP-A11Y-018, BP-MOTION-010 and BP-TEST-005/007. Hardware verification pending.

2026-12-24, same attempt. Integrated Gradle retry passed testDebugUnitTest and assembleDebugAndroidTest. All nine ScreensaverTest cases passed, including recovery and canvas sizing. See work/t168/build2.log and TEST-os.yaai.tv.ScreensaverTest.xml. Main owns device checks and subsequent queue edits in DialogueCheck.

2026-12-24 Claude Opus 5.6 independent code PASS. Main ran the screensaver instrumentation successfully and forced the emulator app to stop in Guest preview. Relaunch with MAIN and HOME changed PID 3054 to 3234 and restored the clock with a WindowManager screen-bright lock before the picker. The emulator host later exited 139 during the extended check. No long-run hardware claim.

2026-12-24 integrated check PASS. 248 Android tests, queue and screensaver instrumentation, 150 Rust tests with one ignored, lint and doc links passed. Private target/debug 20,362,084 KiB below cleanup threshold.
