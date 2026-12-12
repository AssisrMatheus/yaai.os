# T-017: jellyfin

- Goal: G3
- Agent: TV library jellyfin
- Oracle: cargo test -p yaai-tv library::jellyfin and cargo clippy -p yaai-tv --all-targets -- -D warnings
- Attempts: 0/3
- Depends on: none
- Children: none

## Objective

Implement jellyfin session for the TV worker using existing adapter and profile store.

## Done when

- [ ] Restore, pairing, list, open, search, paging, back, stream plans and grant isolation covered by offline tests and review.
- [ ] Applicable regression checks and docs are current

## Notes / evidence

- Write scope and exclusions: apps/tv/src/library/jellyfin.rs and assigned log. No device, real accounts, server, credentials, browser or commits.
- Governing references: docs/specs/tv-library.spec.md and jellyfin-source.spec.md
- Evidence and artifact locations:

## Questions

Append dated questions, options, recommendations and answers.

## Attempt log

Append attempts, validations, escalations and closure per docs/agents.md.
