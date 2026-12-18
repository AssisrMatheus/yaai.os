# T-146: Prefetch the next content on TV

- Goal: G3
- Agent: orchestrator (main session), with implementation children per slice
- Oracle: emulator then Shield sif. Focus a navigation tab for two seconds, press OK: the destination shows content with no loading scene. Hold focus on a YouTube recording for two seconds, press OK: first frame without the opening wait. `cargo test -p yaai-tv -p yaai-youtube-source` and `gradle -p apps/tv testDebugUnitTest` pass.
- Attempts: 1/3
- Depends on: none
- Children: none

## Objective

Libraries, feeds and playback feel loaded on open because TV reads the likely next content on focus intent, under docs/specs/tv-prefetch.spec.md.

## Done when

- [x] Profile hover, navigation tab focus, collection list focus, shelf edge and paged grid each prefetch as the spec's Intents table says
- [x] The first matching open takes the prefetched result with no second network read
- [x] A focused YouTube recording is prepared and its opening bytes are served to the player
- [x] A prefetch never changes the visible screen, history or focus
- [x] The rule exists as an invariant and best-practice rules
- [x] Verified on the emulator and on Shield sif, then pushed
- [x] Applicable regression checks and docs are current

## Notes / evidence

- Write scope and exclusions: apps/tv, packages/youtube-source, docs. Children get disjoint paths.
- Governing references: docs/specs/tv-prefetch.spec.md, INV-UI-009, BP-NAV-003, BP-NAV-015 to 017, BP-CACHE-024, BP-PERF-012
- Evidence and artifact locations: work/t146

## Questions

None.

## Attempt log

- 2026-12-18 attempt 1, orchestrator (claude-fable-5-2). Approach: single-use prefetch on focus intent. Spare library sessions adopted by the matching route, a read-ahead buffer on the YouTube account worker, prepared recordings and opening bytes in memory. Docs first in docs/specs/tv-prefetch.spec.md.
- Jobs started 2026-12-18. Antigravity refused both first launches for quota, redrawn.
  - library worker: claude-opus-5-5 high, writes apps/tv/src/library/**
  - YouTube worker: claude-opus-5-5 medium, writes packages/youtube-source/**, apps/tv/src/youtube.rs, apps/tv/src/youtube/**
  - opening bytes: claude-opus-5-5 medium after Codex hit its usage limit, writes HeadStart.kt, VideoSurface.kt, HeadStartTest.kt
  - orchestrator: docs, HomeActivity.kt, Prefetch.kt, other Kotlin
- All three slices returned 2026-12-18. Orchestrator checked each diff, then ran cargo fmt, clippy and test for the workspace, Kotlin unit tests, pnpm format:check, pnpm test and bin/doc-links check: all pass. pnpm lint fails only on the vendored design skills under .claude/skills/emil-*.
- Owner asked mid-task for two additions, both done: prefetch the profile that opens focused, and time the navigation prefetch.
- Shield sif, household build, cold start, one sample each, old build then new, timed from HDMI capture:
  - profile to Home content: about 5.9 s, now about 0.5 s
  - Library: 1.4 s, now with the key press
  - Videos: 0.75 to 1.0 s, now 0.2 s
  - Live: 0.8 to 1.3 s, now 0.6 to 0.9 s (artwork dominates)
  - OK to first picture on a rested-on YouTube recording: 1.0 s, now 0.8 s (different videos, one sample)
- Navigation trace on the Shield with temporary logs, since removed: Right, Right, OK at about 700 ms a key gives the Videos feed 53 ms after OK (prefetch finished 420 ms earlier). The same keys in one burst give it 596 ms after OK, joined to the read that started on the first Right.
- First independent review failed with six findings, all fixed: an activation waited behind queued prefetches, opening bytes could start during playback, debug logs, the prepared recording survived a viewer write, Covers missed five files, and the two specs disagreed on the Twitch plan lifetime.
- Accidents during testing, reported to the owner: a mistimed key sequence played library episodes for under a minute on the Shield and the emulator, which moved resume points, and two YouTube videos were played for a few seconds each for the play timing.
- Limits: no pre-buffer for library titles, broadcasts or TV stations. Opening bytes stop at 8 MiB. The shelf that leads Home still follows the first source to publish, and with prefetch that source varies more between opens.
- Rust cleanup: target/debug at 17.7 GiB, under the 20 GiB line, left alone. Emulator stopped.
- Second independent validation 2026-12-18: PASS on all six fixes and the later additions. Its one non-blocking note (a recording was not prepared again after Play or a dropped prefetch) is fixed. Household build reinstalled on the Shield, profiles kept.
