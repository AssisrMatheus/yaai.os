# T-016: plex

- Goal: G3
- Agent: TV library plex
- Oracle: cargo test -p yaai-tv library::plex and cargo clippy -p yaai-tv --all-targets -- -D warnings
- Attempts: 1/3
- Depends on: none
- Children: none

## Objective

Implement plex session for the TV worker using existing adapter and profile store.

## Done when

- [ ] Restore, pairing, list, open, search, paging, back, stream plans and grant isolation covered by offline tests and review.
- [ ] Applicable regression checks and docs are current

## Notes / evidence

- Write scope and exclusions: apps/tv/src/library/plex.rs and assigned log. No device, real accounts, server, credentials, browser or commits.
- Governing references: docs/specs/tv-library.spec.md and plex-source.spec.md
- Evidence and artifact locations:

## Questions

Append dated questions, options, recommendations and answers.

## Attempt log

Append attempts, validations, escalations and closure per docs/agents.md.

### 2026-12-12 attempt 1 · TV library Plex · OpenAI GPT-6

Implement the typed session in `apps/tv/src/library/plex.rs`. Exercise the existing Plex adapter through a scripted offline transport and a disposable profile store. Keep page cursors server-scoped and save grants before entering the library. Oracle as above.
