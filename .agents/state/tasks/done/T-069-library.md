# T-069: Integrate unified Library sidebar Home categories playback settings and show actions

- Goal: G3
- Agent: TV implementation
- Oracle: Scoped unit tests and TV remote walkthrough of objective
- Attempts: 2/3
- Depends on: T-068
- Children: none

## Objective

Integrate unified Library sidebar Home categories playback settings and show actions.

## Done when

- [x] Integrate unified Library sidebar Home categories playback settings and show actions
- [x] Applicable regression checks and docs are current

## Notes / evidence

- Write scope and exclusions: Android Library, navigation, player actions, Settings and localized strings. No household account changes.
- Governing references: TV Home, show, Settings and Library pages.
- Evidence and artifact locations: work/t69/ and handoff/2026-12-12-unified-library.md

## Questions

None.

## Attempt log

2026-12-12 orchestrator Codex Astra attempt 1. Reuse search identities, featured shelves and player switching. Test with Gradle and Android TV. Initial debug 20135208 KiB.
2026-12-12 validation failed on calling season used as series header and loss of Home or Search caller. Attempt 2 separates display heading from parent and restores caller via a fresh query and display anchor. Added CatalogLocationTest.

2026-12-12 independent Codex GPT-6 validation. Attempt 2 PASS. CatalogLocation tests and Shield show, parent, category and collection walkthroughs passed. Playback changes reviewed without changing household history.
Combined Rust cleanup at handoff measured 21007272 KiB before and 0 KiB after dev cleanup.
