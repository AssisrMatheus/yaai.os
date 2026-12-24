# T-168: Install signed update on Shield preserving viewer data and verify launch

- Goal: G1
- Agent: main, Codex GPT-6.3 Astra
- Oracle: gradle -p apps/tv testDebugUnitTest passes, verify objective by focused tests or device observation
- Attempts: 1/3
- Depends on: T-165, T-166, T-167
- Children: none

## Objective

Install signed update on Shield preserving viewer data and verify launch.

## Done when

- [x] Install signed update on Shield preserving viewer data and verify launch
- [x] Applicable regression checks and docs are current

## Notes / evidence

- Write scope and exclusions: signed household APK, Shield update and launch check. No publication.
- Governing references: apps/tv/README.md
- Evidence and artifact locations: work/t168

## Questions

None.

## Attempt log

2026-12-24 attempt 1. Main pulled main at c028e4d2, restored SDK 36, NDK r27c and TV emulator from the pinned archives. Verified the installed Shield 0.4.0 certificate and kept its APK in work/t168. The owner requested installation immediately after tests, including during playback.

The first signed APK matched the installed signer. Install with adb install -r succeeded and device SHA-256 matched the local build (39da0559). Android reported HomeActivity resumed. T-167 review identified a late failure edge and the correction requires a replacement build.

2026-12-24 verified final signed household build with tvPublication=true, ARMv7 and ARM64. adb install -r succeeded and the installed APK SHA-256 matched 4d95de93131a876866b164ec932c2a3f6f3bc6541bd80dd2a15cc6ed5a6114cd. HomeActivity resumed. Evidence in work/t168/certs, replacement.sha, device.sha, launch.log and install.log. No public release.

2026-12-24 integrated check PASS. 248 Android tests, queue and screensaver instrumentation, 150 Rust tests with one ignored, lint and doc links passed. Private target/debug 20,362,084 KiB below cleanup threshold.
