# T-008: profiles

- Goal: G3
- Agent: profiles worker
- Oracle: cargo test and clippy for owned package, inspect real implementation and deterministic edge tests
- Attempts: 0/3
- Depends on: none
- Children: none

## Objective

Implement portable Diesel device profile and per-profile queue persistence with safe migrations. Test restart, wrong-profile protection and isolation. Own packages/profile-store and docs/specs/profile-store.spec.md. Reuse T-006 snapshots.

## Done when

- [ ] Objective covered by deterministic tests and governing spec
- [ ] Scoped checks and self-review pass

## Notes / evidence

Parent T-003 owns workspace registration, lockfile, spec index, live checks and integration. Follow docs/architecture/layers.md. No hardware, server, credentials or browser access.

## Questions

None pending.

## Attempt log
