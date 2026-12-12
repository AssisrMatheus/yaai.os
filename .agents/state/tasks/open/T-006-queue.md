# T-006: queue

- Goal: G3
- Agent: queue worker
- Oracle: cargo test and clippy for owned package, inspect real implementation and deterministic edge tests
- Attempts: 0/3
- Depends on: none
- Children: none

## Objective

Profile-bound mixed queue in packages/services/src/queue.rs and docs/specs/queue.spec.md. Test add, edit, remove, select, next, previous, failure, profile isolation and persistence roundtrip.

## Done when

- [ ] Objective covered by deterministic tests and governing spec
- [ ] Scoped checks and self-review pass

## Notes / evidence

Parent T-003 owns workspace registration, lockfile, spec index, live checks and integration. Follow docs/architecture/layers.md. No hardware, server, credentials or browser access.

## Questions

None pending.

## Attempt log
