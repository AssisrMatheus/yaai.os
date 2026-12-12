# T-009: identity

- Goal: G3
- Agent: identity worker
- Oracle: cargo test and clippy for owned package, inspect real implementation and deterministic edge tests
- Attempts: 0/3
- Depends on: none
- Children: none

## Objective

Conservative Plex and Jellyfin reconciliation by scoped external IDs, kind, episode, edition and version. Preserve all source choices and avoid false merges. Test ambiguity and stable ordering. Own packages/services/src/identity.rs, its module export and docs/specs/identity.spec.md.

## Done when

- [ ] Objective covered by deterministic tests and governing spec
- [ ] Scoped checks and self-review pass

## Notes / evidence

Parent T-003 owns workspace registration, lockfile, spec index, live checks and integration. Follow docs/architecture/layers.md. No hardware, server, credentials or browser access.

## Questions

None pending.

## Attempt log
