# T-166: Hold OK removes one occurrence in both queue views

- Goal: G1
- Agent: Claude Opus 5.6 and main
- Oracle: gradle -p apps/tv testDebugUnitTest passes, verify objective by focused tests or device observation
- Attempts: 1/3
- Depends on: none
- Children: none

## Objective

Hold OK removes one occurrence in both queue views.

## Done when

- [x] Hold OK removes one occurrence in both queue views
- [x] Applicable regression checks and docs are current

## Notes / evidence

- Write scope and exclusions: queue drawer, playback choices and tests.
- Governing references: tv-queue.screen, youtube-home.screen.
- Evidence and artifact locations: work/t168/queue-check.log.

## Questions

None.

## Attempt log

2026-12-24 implementation sub-agent, Claude Opus 5.6, attempt 1. The previous provider was cancelled before any edits. Hold OK sends remove for the held occurrence in the Queue drawer and on the queue shelf. Focus moves to the next occurrence, else the previous one. YouTube watch history stays in the drawer's action list, and hold on the related shelf still opens it. Changed QueueMenu.kt, PlaybackChoices.kt, the showPlaybackChoices hunks and the shelfFocus field in HomeActivity.kt, PlaybackControlsTest.kt, youtube-home.screen.md and its .old entry. The Gradle oracle was not run because the orchestrator owns Gradle. The build needs the orchestrator's queueAction shelfRemoval parameter. Next: integrate that, update tv-queue.screen.md, run the oracle and check on a device.

2026-12-24 Claude Opus 5.6 independent code PASS. Main ran the queue instrumentation on TV API 36 using duplicate titles. Two holds sent exactly remove 2 and remove 3 from the drawer and playback shelf. Focus selection covered by PlaybackControlsTest. No edits to the household queue.

2026-12-24 integrated check PASS. 248 Android tests, queue and screensaver instrumentation, 150 Rust tests with one ignored, lint and doc links passed. Private target/debug 20,362,084 KiB below cleanup threshold.
