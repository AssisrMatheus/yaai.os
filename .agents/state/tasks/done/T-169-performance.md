# T-169: TV playback performance

- Agent: main
- Oracle: compare repeated playback changes on constrained AVD, check resource lifetime and frame timing, run TV tests and lint, verify publication and Shield launch.
- Attempts: 1/3
- Depends on: none
- Children: none

## Objective

Reduce memory and UI pressure across video changes while preserving playback and disk buffering.

## Done when

- [x] Reproduce or simulate repeated changes, measure before and after, test cleanup and regressions.
- [x] Publish signed patch and verify Shield install.

## Notes / evidence

Main owns TV, docs, release and devices. See docs/specs/android-video.spec.md and work/t169.

## Attempt log

2026-12-24 Codex main 1. Baseline 1b089347. Two cores, 1536 MiB requested. Read-only reviews for playback and UI.

Main, 2026-12-24. Android TV 36, 2 cores, 1536 MiB, 1080p60 SwiftShader. Before changes debug logcat showed playback close before each new open and no video drops in the first six closes. Release measurements use the same optimized x86_64 Rust library and the household variant with the debug signing identity for the AVD. Open Search, submit Veritasium, choose channel and first upload. Press Down, wait three seconds, reset dumpsys gfxinfo os.yaai.tv, press OK. Capture dumpsys meminfo os.yaai.tv and player thread count after seven seconds. Repeat Down, wait three seconds and OK five more times, then collect gfxinfo framestats, logcat and Back. Discard early AVD runs interrupted by host termination. See work/t169/baseline-* and optimized-*.

Reviewed changes from 1b089347 against BP-PERF-001 through 005, 008 through 010, 015, BP-ASSET-003/004, BP-NAV-012, BP-TEST-001/002/013 and UI state, tokens, motion, forms and accessibility. Preserve the closing fade and cancel stale requests without touching writes. No open blocking findings. Initial incremental Kotlin metadata failure and compiler heap exhaustion resolved with full in-process compilation and 5 GiB Gradle heap. Gradle testDebugUnitTest assembleHousehold assembleDebugAndroidTest assembleDebug passed, 250 tests, bin/lint apps/tv and bin/doc-links check passed. See accepted.log, lint.log and docs.log. Loopback accepted-stall.log reproduced dispatcher cancellation missing the open body, then session retirement interrupted the read within 500 ms. No change to disk or sample budgets.

Release comparison at 6663b758. Mean of six PSS samples 303.8 to 288.3 MiB. Native allocated bytes averaged 174.9 to 153.5 MiB. Android gfxinfo UI frames 288 to 258, median 18 to 16 ms, p90 unchanged at 48 ms, p95 69 to 85 ms, missed deadlines 191 to 196, slow UI thread counts 30 to 19. Software rendering dominated slow draw submissions. These timings are not input-to-presentation times. No general speedup established. The new run paired seven ExoPlayer initializations with seven releases including Back. Search restored focus and artwork. cargo test --locked -p yaai-tv -p tv-release passed 155 tests, one ignored.

The full catalogue allocation case also passed separately with --ignored. Android instrumentation queue, browse, screensaver and dialogue returned -1 and passed. In the faster run (three seconds of playback and two seconds for the shelf, reverse build order), logcat recorded six replacements on the updated version and only five on baseline, so those are different workloads. Perfetto v60.0 captured FrameTimeline, UI traversal and input events over a partial window, with concurrent host test load. Do not use those frame distributions to claim a speedup. See frames.trace, frames.sql and rapid-*-final.log. AVD stopped.

### Validation 2026-12-24, Claude Opus 5.6 High, attempt 1, PASS

Independent review of 1b089347..6663b758 and recorded evidence passed the performance and cleanup criterion. Each of six samples showed 27 malloc-backed bitmaps (21766 KiB) before and 3 (560 KiB) after. Native memory still drifted up slightly within each run. The new code reloads nearby artwork on Back. No broad speed claim. Narrowed the channel-switch wording in b890dca because Shuffle may close first.

Main verified the release criterion. bin/tv-release --publish --json pushed 5adee95b to main and published tv-v0.4.1. GitHub download, signed file and installed base.apk match SHA-256 8eee09543507d165c02cf6bddb891687f4f19f843d31512f4767aef8e2eb89b3. Shield adb install -r succeeded, version 4001, HomeActivity resumed and HDMI showed the profile picker. See work/t169/publication.json, hashes, device.sha, install.log, launch.log and version.log. No Shield playback benchmark. Cargo metadata confirmed private paths. Kept 20847236 KiB debug tree below threshold. Accepted.
