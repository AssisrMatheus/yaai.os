# T-006: queue

- Goal: G3
- Agent: queue worker
- Oracle: cargo test and clippy for owned package, inspect real implementation and deterministic edge tests
- Attempts: 1/3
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

2026-12-12 attempt 1, queue worker, Codex Astra medium. Implement one profile-bound queue with distinct occurrence IDs so repeated titles can move independently. Exchange snapshots for repository integration. Check via cargo test and clippy for yaai-services.

Changed `docs/specs/queue.spec.md`, `packages/services/src/queue.rs`, `packages/services/src/lib.rs` and this log. Distinct occurrence IDs preserve selection across moves. A failed occurrence waits for explicit retry so automatic advancement cannot loop. Playback request freshness and profile source authorization belong to the caller.

Evidence for attempt 1 on 2026-12-12, all final commands exited 0.

- `cargo fmt -p yaai-services -- --check`, `cargo check -p yaai-services --all-targets`, `cargo clippy -p yaai-services --all-targets -- -D warnings`, `RUSTDOCFLAGS="-D warnings" cargo doc -p yaai-services --no-deps --document-private-items`. Fixed two initial rustdoc link warnings.
- `cargo test -p yaai-services` ran 8 queue and 5 existing service tests, zero failures or ignored. Tests in `packages/services/src/queue.rs` exercise mixed order, repeated items, moves, removals, navigation, failed playback, retry, profile mismatch, atomic errors and restore including malformed snapshots.
- `pnpm exec oxfmt --check docs/specs/queue.spec.md`, `bin/doc-links check docs/specs/queue.spec.md packages/services`, `bin/doc-links check docs/` and `git diff --check -- packages/services`. Earlier unrelated Plex links resolved during concurrent work.

Self-review in changes mode covered rust, rust-errors, rust-ownership, module-design, data-boundaries, layers, code-organization, security and testing. Checked BP-RUST-002/044–049/059/064/069/121, BP-MOD-002/006/011, BP-DATA-002/014/015, BP-LAYER-002, BP-ORG-004, BP-SEC-019/020, BP-TEST-002/006/007/013. BP-RUST-045 justified by the no-new-dependency brief. QueueError implements Error and Display directly as in the existing service. Zero open findings.

Ready for independent validation. T-003 owns durable storage, playback wiring, device verification and workspace gates. The roundtrip verifies plain snapshot data only.

### Validation 2026-12-12, Codex Astra, attempt 1, PASS

Fresh check_queue reviewer compared c8775ec to lib.rs 149bac3, queue.rs e1af16e and queue.spec.md 4488cf7. Reproduced 13 passing tests, Clippy, formatting and doc links. Verified profile mismatch precedes entry checks, rejected edits are atomic and malformed snapshots fail. No service gaps. T-003 owns disk, playback and UI. Private debug 1434908 KiB retained.
