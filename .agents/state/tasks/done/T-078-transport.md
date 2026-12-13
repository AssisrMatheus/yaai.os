# T-078: Shared video overlay and buffering

- Goal: G3
- Agent: transport
- Oracle: TV tests and Android household build, Shield verification by parent
- Attempts: 1/3
- Depends on: none
- Children: none

## Objective

Shared video overlay and buffering per docs/screens/live-tv.screen.md and docs/specs/live-tv.spec.md.

## Done when

- [x] Shared video overlay and buffering per TV contract
- [x] Applicable regression checks and docs are current

## Notes / evidence

- Write scope and exclusions:
- Governing references:
- Evidence and artifact locations:

## Questions

Append dated questions, options, recommendations and answers.

## Attempt log

Append attempts, validations, escalations and closure per docs/agents.md.

### 2026-12-12 attempt 1 · transport · OpenAI Codex

Use playback.xml, PlayerStrip and PlaybackClock with TV actions. Keep a single attached surface through guide changes. Use elapsed time and position for stalled playback so rendering frequency cannot create a stall. Oracle is PlaybackControlsTest plus integrated Android build and Shield checks owned by the orchestrator.

The orchestrator authorized the small HomeActivity.kt extraction. LivePlayback.kt now inflates playback.xml and binds PlayerStrip, PlaybackWait, PlaybackTimeline, PlaybackClock and SeekPreview. PlayerStrip.kt shares the solid material treatment and caption inset logic. PlaybackControlsTest.kt covers action availability, repeated renders, stall threshold, recovery and pause. The three-second stall threshold runs against monotonic time on the existing player tick. The stationary localized message remains visible with motion off.

| Before                                        | After                                                | Why                                         |
| --------------------------------------------- | ---------------------------------------------------- | ------------------------------------------- |
| Separate rectangular controls                 | Shared player controls with TV action labels         | BP-UI-001, BP-A11Y-005 and BP-NAV-012       |
| No progress feedback in a docked picture      | Picture-level status, shared spinner and pause reset | BP-STATE-008, BP-A11Y-028 and BP-MOTION-010 |
| Music explicitly removes the strip background | Initialize shared materials before NowPlaying.show   | BP-TOKEN-017 preserves that override        |

Scoped yaai-code-review, changes mode. Checked UI, state, semantic tokens, motion, accessibility, navigation, forms, assets, localization, testing, module design and native behaviour. No open code findings. Scoped git diff --check and bin/doc-links check both exited 0. The parent owns Android and device checks, including remote, pointer, large text, buffering, reduced motion and hardware playback. No direct device observations by this worker.

Observed parent-run assembleHousehold and testDebugUnitTest in work/live/shield/groups-build.log, BUILD SUCCESSFUL in 1m 4s. PlaybackControlsTest XML recorded 11 tests, zero skips, failures or errors.

2026-12-12 accepted by the orchestrator. Independent checks and integration evidence in handoff/2026-12-12-shield-live-tv.md. Shared private debug target measured 18,031,300 KiB, below threshold. Kept the warm build.
