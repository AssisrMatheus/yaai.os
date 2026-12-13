# T-075: guide-view

- Goal: G3
- Agent: guide-view implementer
- Oracle: cargo test -p yaai-tv and Android debug build, exercise guide on emulator
- Attempts: 1/3
- Depends on: none
- Children: none

## Objective

Implement guide-view per live TV contract below.

## Done when

- [x] Contract exercised with synthetic provider data
- [x] Applicable regression checks and docs are current

## Notes / evidence

- Write scope and exclusions: apps/tv/src/main/kotlin/os/yaai/tv/LiveGuide*.kt only, plus this record.
- Governing references: docs/specs/live-tv.spec.md and docs/architecture/vision.md.
- Evidence and artifact locations:

## Questions

Append dated questions, options, recommendations and answers.

## Attempt log

Append attempts, validations, escalations and closure per docs/agents.md.
Own LiveGuide*.kt under TV main. Render full and compact guide, pointer and focus. Compile via orchestrator.

2026-12-12 · Attempt 1 · implementation · Codex Astra. Reuse Vision controls, accessible Android buttons and a retained pool for five rows, three over playback. Keep editorial geometry fixed as focus moves. Guide Rust owner supplies a two-hour window, interaction tokens and menu projection. Orchestrator owns documentation, resources, emulator and build.

2026-12-12 · Attempt 1 continued. Added LiveGuide.kt with full, compact and simplified layouts. In the simplified layout, 8 stations remain beside 8 scheduled slots and a 42% picture above details. Channel logos share a two-request limit and 32-entry cache per guide. Keep their slot reserved behind a number fallback.

- Orchestrator build evidence work/live/gradle.log initially failed during parallel work before resources were available. work/live/build.log then reports assembleDebug BUILD SUCCESSFUL in 11s. Final startup and compact material tweaks require the integrated rebuild.
- bin/doc-links check docs/screens/live-tv.screen.md apps/tv/src/main/kotlin/os/yaai/tv/LiveGuide.kt returned check ok findings=0. Whitespace inspection clean.
- Self-review, changes mode. BP-UI-006 and BP-STATE-021 pass through the Rust projection. BP-TOKEN-023 and BP-TOKEN-028 use stable weight, tabular clocks and safe edges. Corrected BP-A11Y-013 and BP-A11Y-022 short edge cells by reserving focusable space. BP-PERF-014 native targets and logos recycle within the projected viewport. BP-I18N-001 corrected state labels for saved, pinned and scheduled items. No animation for rapid remote moves. Verify on-device six buttons, cursor, larger scale, translations and frame timings via T-072. No physical device observations by this worker.

### Validation 2026-12-12, Codex Astra, attempt 1, PASS

- From a5405be, independent validation passed the provider, guide and native view checks. See T-072 for the session issues and corrections. Cargo TV tests include the large synthetic movie fixture. Integrated Android debug build and unit tests passed. See work/live/build6.log, restored12.png, expanded12.png, compact12.png and simple12.png. No physical playback claims.
