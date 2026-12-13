# T-074: guide

- Goal: G3
- Agent: guide implementer
- Oracle: cargo test -p yaai-tv and Android debug build, exercise guide on emulator
- Attempts: 1/3
- Depends on: none
- Children: none

## Objective

Implement guide per live TV contract below.

## Done when

- [x] Contract exercised with synthetic provider data
- [x] Applicable regression checks and docs are current

## Notes / evidence

- Write scope and exclusions: apps/tv/src/guide.rs and guide/ only, plus this task log.
- Governing references: docs/specs/live-tv.spec.md, docs/screens/live-tv.screen.md.
- Evidence and artifact locations: apps/tv/src/guide/tests.rs.

## Questions

Append dated questions, options, recommendations and answers.

## Attempt log

Own apps/tv/src/guide.rs and guide/. Virtualized pure guide, actions and preferences. Tests.

2026-12-12 attempt 1, Codex Astra guide implementer. Reuse shared roving focus with a time anchor and filtered row indices. Project only visible stations and schedule cells from sorted programme slices. No effects on hover. Scope apps/tv/src/guide.rs and guide/. See docs/specs/live-tv.spec.md.

Same attempt, simplified switcher added per updated inbox. Implemented apps/tv/src/guide.rs and guide/{menu,view,tests}.rs. cargo test -p yaai-tv --quiet passed 80 tests, including eight headless guide traces. Tested 20,000 rows and dense schedules, lazy VOD, empty EPG, full/compact/simple input, stale pointer clicks, reminder cancellation, quality selection, pin and favourites. rustfmt --edition 2024 --check apps/tv/src/guide.rs, cargo clippy -p yaai-tv --lib -- -D warnings and bin/doc-links check apps/tv/src/guide.rs apps/tv/src/guide/ passed. All-target clippy reported only two unrelated semicolons in live.rs, reported to parent.

yaai-code-review changes: fixed BP-STATE-025 and BP-NAV-012 by restoring refresh focus by station identity and rejecting stale callbacks. Covered BP-TEA-002, BP-PERF-014, BP-A11Y-017 and BP-A11Y-018 headlessly. No known open guide findings. Parent owns integration docs, device input, cursor, translated layout and independent checks.

Continuation of attempt 1, 2026-12-12. Added apps/tv/src/guide/filters.rs and updated guide.rs plus guide/{menu,view,tests}.rs per docs/specs/live-tv.spec.md#filters. Confirmed provider facets, working requires ready, guided counts, toolbar return, stale/background exclusion, six-option viewport over 1,000 categories. Kept preview, navbar, following programme and three-row view. Self-review BP-NAV-012 and BP-STATE-025 fixed pointer hover moving the menu window, covered by replay. cargo test -p yaai-tv guide --quiet 12 passed. cargo test -p yaai-tv --quiet 87 passed, one ignored. rustfmt --edition 2024 --check apps/tv/src/guide.rs, scoped doc-links and cargo clippy -p yaai-tv --lib -- -D warnings passed. Native observations remain with T-072.

### Validation 2026-12-12, Codex Astra, attempt 1, PASS

- From a5405be, independent validation passed the provider, guide and native view checks. See T-072 for the session issues and corrections. Cargo TV tests include the large synthetic movie fixture. Integrated Android debug build and unit tests passed. See work/live/build6.log, restored12.png, expanded12.png, compact12.png and simple12.png. No physical playback claims.
