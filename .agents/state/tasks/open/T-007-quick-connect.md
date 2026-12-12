# T-007: quick-connect

- Goal: G3
- Agent: quick-connect worker
- Oracle: cargo test and clippy for owned package, inspect real implementation and deterministic edge tests
- Attempts: 0/3
- Depends on: none
- Children: none

## Objective

Jellyfin Quick Connect initiate, poll and exchange into real session with safe errors. Test pending, denied, expiry, success and secret redaction. Own packages/jellyfin-source/src and docs/specs/jellyfin-source.spec.md.

## Done when

- [ ] Objective covered by deterministic tests and governing spec
- [ ] Scoped checks and self-review pass

## Notes / evidence

Parent T-003 owns workspace registration, lockfile, spec index, live checks and integration. Follow docs/architecture/layers.md. No hardware, server, credentials or browser access.

## Questions

None pending.

## Attempt log
