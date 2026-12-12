# T-014: accounts

- Goal: G3
- Agent: Codex Astra medium
- Oracle: cargo test -p yaai-profile-store and cargo clippy -p yaai-profile-store --all-targets -- -D warnings
- Attempts: 0/3
- Depends on: none
- Children: none

## Objective

Persist and remove provider grants independently for each profile in Rust, with migrations, restart, redaction and isolation tests. Never store client secrets or temporary access tokens.

## Done when

- [ ] Persist and remove provider grants independently for each profile in Rust, with migrations, restart, redaction and isolation tests. Never store client secrets or temporary access tokens.
- [ ] Applicable regression checks and docs are current

## Notes / evidence

- Write scope and exclusions: packages/profile-store/ and docs/specs/profile-store.spec.md. No device, server, credentials, browser or commits.
- Governing references: docs/architecture/layers.md and assigned spec.
- Evidence and artifact locations:

## Questions

Append dated questions, options, recommendations and answers.

## Attempt log

Append attempts, validations, escalations and closure per docs/agents.md.
