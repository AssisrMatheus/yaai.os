# T-015: timed-lyrics

- Goal: G3
- Agent: Codex Astra medium
- Oracle: cargo test -p yaai-player and cargo clippy -p yaai-player --all-targets -- -D warnings
- Attempts: 0/3
- Depends on: none
- Children: none

## Objective

Parse synchronized LRC including enhanced word timing and offsets in Rust. Return active line, word and progress on arbitrary seeks. Bound and test malformed, missing and multilingual input.

## Done when

- [ ] Parse synchronized LRC including enhanced word timing and offsets in Rust. Return active line, word and progress on arbitrary seeks. Bound and test malformed, missing and multilingual input.
- [ ] Applicable regression checks and docs are current

## Notes / evidence

- Write scope and exclusions: packages/player/src/lyrics.rs, module registration in packages/player/src/lib.rs and docs/specs/player.spec.md. No device, server, credentials, browser or commits.
- Governing references: docs/architecture/layers.md and assigned spec.
- Evidence and artifact locations:

## Questions

Append dated questions, options, recommendations and answers.

## Attempt log

Append attempts, validations, escalations and closure per docs/agents.md.
