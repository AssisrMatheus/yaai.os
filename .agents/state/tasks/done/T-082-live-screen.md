# T-082: live-screen

- Goal: G3
- Agent: live-screen implementation
- Oracle: cargo test -p yaai-tv and Android unit tests, see objective
- Attempts: 2/3
- Depends on: none
- Children: none

## Objective

Implement live-screen for Vision Live.

## Done when

- [x] live-screen meets the contract in docs/screens/livestreams.screen.md
- [x] Applicable regression checks and docs are current

## Notes / evidence

- Write scope and exclusions: Streams*.kt under Android main and test. T-080 owns the ICU catalogue, integration, docs and emulator.
- Governing references: docs/architecture/vision.md, docs/screens/livestreams.screen.md
- Evidence and artifact locations: work/streams and the Live handoff.

## Questions

## Attempt log

2026-12-12 attempt 1, implementation, Codex GPT-6.3-Astra. Plan: project the active feed into shelves or a grid, reuse Vision controls, bind visible images only, and replay focus/filter updates on the JVM. Integrated Gradle runs and device reserved for T-080.

2026-12-12 attempt 1 result. StreamsPage, StreamsRows, StreamsArt and StreamsState in apps/tv/src/main/kotlin/os/yaai/tv, StreamsTest under test. Integrated main Kotlin compiled in work/streams/build.log before the JDK 27 jlink failure. Independently compiled the four final Kotlin files and test with Gradle-cached K2JVMCompiler 2.2.10 using debug classes and API 36, then java org.junit.runner.JUnitCore os.yaai.tv.StreamsTest passed 6/6. bin/doc-links check docs/screens/livestreams.screen.md and git diff --check passed. yaai-code-review included BP-ASSET-008 (fixed opaque and traversal URI rejection), BP-STATE-013/025, BP-A11Y-018, BP-NAV-012, BP-TOKEN-023 and BP-PERF-014. Headless only. T-080 retains integrated Android, remote, pointer, artwork and performance checks.

2026-12-12 validation 1, Codex, FAIL. Focus anchor lost during playback and gamepad A/B swallowed. Attempt 2 by orchestrator will retain logical anchors during playback and exercise the two gamepad keys.

2026-12-12 attempt 2, Codex. Anchored selection while playback owns focus and mapped gamepad A and B. Independent validation PASS for ffc5c59 precommit tree, eight stream tests and the updated emulator fixture in work/streams/fixture.log. Real provider artwork and hardware timings remain unverified. Combined cleanup in T-080.
