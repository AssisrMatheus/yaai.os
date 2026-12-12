# T-004: jellyfin

- Goal: G3
- Agent: jellyfin worker
- Oracle: cargo test and clippy for owned package, inspect real implementation and deterministic edge tests
- Attempts: 0/3
- Depends on: none
- Children: none

## Objective

Real jellyfin HTTP adapter for login, library paging, search, resume and direct playback metadata. Test wire responses, pagination and errors without leaking tokens. Own packages/jellyfin-source and docs/specs/jellyfin-source.spec.md.

## Done when

- [ ] Objective covered by deterministic tests and governing spec
- [ ] Scoped checks and self-review pass

## Notes / evidence

Parent T-003 owns workspace registration, lockfile, spec index, live checks and integration. Follow docs/architecture/layers.md. No hardware, server, credentials or browser access.

## Questions

None pending.

## Attempt log
