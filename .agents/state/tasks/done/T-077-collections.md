# T-077: Named groups model and membership

- Goal: G3
- Agent: collections
- Oracle: TV tests and Android household build, Shield verification by parent
- Attempts: 1/3
- Depends on: none
- Children: none

## Objective

Named groups model and membership per docs/screens/live-tv.screen.md and docs/specs/live-tv.spec.md.

## Done when

- [x] Named groups model and membership per TV contract
- [x] Applicable regression checks and docs are current

## Notes / evidence

- Write scope and exclusions:
- Governing references:
- Evidence and artifact locations:

## Questions

Append dated questions, options, recommendations and answers.

## Attempt log

Append attempts, validations, escalations and closure per docs/agents.md.

### 2026-12-12 · Attempt 1 · collections · OpenAI Codex GPT-6

Implemented the Live TV Guide and Behaviours contracts in `apps/tv/src/guide.rs` and
`guide/{filters,groups,menu,tests,view}.rs`. Store groups alongside profile favourites. Reuse the station menu
for checked memberships, preserve group filtering in overlays and tie native dialog replies to the originating menu.
Names are trimmed, unique ignoring case, free of controls and at most 40 Unicode scalar values.

Initial clippy flagged a long update function and an unused result, fixed by isolating dialog routing and filtering.
An initial replay confused the retained station after a reorder with the first row. Moved Up from its actual row.
Final `cargo fmt -p yaai-tv -- --check`, `cargo clippy -p yaai-tv --all-targets -- -D warnings`,
`cargo test -p yaai-tv --quiet` (96 passed, 1 ignored), `git diff --check -- apps/tv/src/guide*`
and `bin/doc-links check` returned 0. Replays include multi-group persistence, stale confirmations,
empty groups, invalid drafts and 12 groups in a six-item window. Evidence is in guide/tests.rs.
Scoped yaai-code-review found no open issues against BP-RUST-003/060/069, BP-MOD-018, BP-TEST-002/007,
BP-STATE-003/008, BP-UI-012, BP-NAV-012, BP-A11Y-017/018 and BP-FORM-020/022.
Native translation, doc coverage for groups.rs, Android integration and Shield checks remain with the orchestrator.

2026-12-12 accepted by the orchestrator. Independent checks and integration evidence in handoff/2026-12-12-shield-live-tv.md. Shared private debug target measured 18,031,300 KiB, below threshold. Kept the warm build.
