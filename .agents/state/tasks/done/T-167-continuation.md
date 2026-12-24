# T-167: Consume watched queue entries at 90% and resume the interrupted sequence after queue priority

- Goal: G1
- Agent: main, Codex GPT-6.3 Astra
- Oracle: gradle -p apps/tv testDebugUnitTest passes, verify objective by focused tests or device observation
- Attempts: 3/3
- Depends on: none
- Children: none

## Objective

Consume watched queue entries at 90% and resume the interrupted sequence after queue priority.

## Done when

- [x] Consume watched queue entries at 90% and resume the interrupted sequence after queue priority
- [x] Applicable regression checks and docs are current

## Notes / evidence

- Write scope and exclusions: TV queue bridge, HomeActivity playback, tests and contracts.
- Governing references: tv-queue.screen, youtube-playback-controls.screen and tv-library.spec.
- Evidence and artifact locations: work/t168

## Questions

None.

## Attempt log

2026-12-24 attempt 1. Main preserved the original shelf, channel, shuffle target or grant-bound library key before queue playback. Count a queued occurrence once at 90% or end and re-read the head after edits. For direct playback match one available occurrence by source and media key. Initial compile overlapped implementation. Kotlin exhausted its default heap. With a 5 GiB Gradle heap and in-process Kotlin the TV build, lint, unit tests and both Android checks passed. Rebuild after adding direct matches.

Claude Opus 5.6 review failed attempt 1. Late failure after watched removal could drop the continuation, boundary could bypass earlier playable entries, and direct Next could select itself. Attempt 2 uses the detached queue state for end and failure, returns the first other occurrence on a boundary and excludes the playing direct match until counted.

Claude Opus 5.6 verified late failure, boundary and direct Next. Attempt 2 failed ordering for A stopped, B playing, C next after removing B. Attempt 3 uses the selected successor from the post-removal snapshot for both playback and shelf, with fallback to earlier available entries. PlaybackControlsTest covers the original case and a failed successor.

2026-12-24 Claude Opus 5.6 independent PASS, attempt 3. The selected successor wins over an earlier stopped item. At the tail, an earlier unfinished item can become Next when the selection falls back to its predecessor. Keep this queue selection policy. Main self-review fixed late completion and stale targets under BP-STATE-012/027 and added regression tests under BP-TEST-005/007. No open blockers. See work/t168/accepted.log, rust-2.log, clippy-2.log.

2026-12-24 integrated check PASS. 248 Android tests, queue and screensaver instrumentation, 150 Rust tests with one ignored, lint and doc links passed. Private target/debug 20,362,084 KiB below cleanup threshold.
