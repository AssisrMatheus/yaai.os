# T-023: queue-labels

- Goal: G3
- Agent: queue-labels worker
- Oracle: cargo test --offline -p yaai-profile-store and scoped Clippy pass
- Attempts: 1/3
- Depends on: none
- Children: none

## Objective

Implement profile-owned display label sidecar separately from opaque queue snapshots. Add ProfileStore::save_labeled_queue(&mut self, owner:ProfileId, queue:&Queue, labels:&[(EntryId,String)]) -> Result<(),StoreError> and queue_labels(&mut self,owner:ProfileId) -> Result<Vec<(EntryId,String)>,StoreError>. Exact entry ID set required, reject blank, oversized (>512 Unicode scalars), controls, duplicates. Save snapshot and labels atomically, retire labels on ordinary save_queue. Existing migration safe, old snapshots return empty labels. Never store endpoints, credentials, artwork or other metadata. Tests cover rollback, migration, profile isolation, reordering and stale label invalidation.

## Done when

- [x] All listed cases verified offline, including stale or invalid inputs
- [x] Applicable regression checks and docs are current

## Notes / evidence

- Write scope and exclusions: packages/profile-store and docs/specs/profile-store.spec.md and assigned log only. No live devices, accounts, services, secrets or other edits.
- Governing references: docs/specs/queue.spec.md, tv-library.spec.md, profile-store.spec.md.
- Evidence and artifact locations: oracle output summarized in attempt 1; no artifacts.

## Questions

Append dated questions, options, recommendations and answers.

## Attempt log

Append attempts, validations, escalations and closure per docs/agents.md.

### 2026-12-12 attempt 1 — implementation worker (Claude Opus 5.5)

- Approach: nullable `profile.queue_labels_json` sidecar column (migration `20261212000002`, CHECK: array and requires `queue_json`). `save_labeled_queue` validates snapshot plus exact entry-ID label set (trimmed, 1..=512 scalars, no controls, no duplicates/missing/extra) and writes both columns in one UPDATE. `save_queue` nulls the sidecar in the same UPDATE. `queue_labels` reads both columns in one select, returns labels in queue order, null as empty, mismatch as `InvalidData`. New `StoreError::InvalidLabel`. Stored label = occurrence ID + text only.
- Changed: `packages/profile-store/src/{lib.rs,labels.rs}`, `packages/profile-store/migrations/20261212000002_queue_labels/{up,down}.sql`, `docs/specs/profile-store.spec.md` (new `#queue-labels` section).
- Tests added: label order/profile isolation/reordering/plain-save retirement/stale label rejection; invalid inputs (blank, control, 513 scalars, duplicate, extra, stale, missing, 512 accepted), missing profiles, SQLite-forced abort rollback of both statements; migration revert+reapply keeps old snapshot unlabeled; stale stored labels and orphaned/non-array sidecar fail closed.
- Oracle: `cargo test --offline -p yaai-profile-store` -> 14 passed, 0 failed. `cargo clippy --offline -p yaai-profile-store --all-targets -- -D warnings` -> exit 0. `cargo fmt -p yaai-profile-store -- --check` -> 0. `bin/doc-links check docs/` -> ok.
- Workspace `cargo check` currently fails in `yaai-jellyfin-source` (`catalogue.rs:305`, E0493) from T-021's uncommitted edits; unrelated. No `StoreError` match exists outside profile-store, so the new variant breaks no caller.
- Reviews: yaai-data-review (BP-STORE-005/010/029 applied: new migration, orphan CHECK, single-statement atomic write) and yaai-code-review -> 0 open findings.
- Gaps: TV bridge (parent) does not yet call the API; no test for concurrent writers (single worker by spec).
- Next: validation.

### Validation 2026-12-12 Antigravity Gemini 4 Neon attempt 1 PASS

8de624d. 14 tests, scoped Clippy, fmt, doc links passed. Atomic migration, rollback and sidecar isolation verified. Private target/debug 20,460,536 KiB, below cleanup trigger. Closed by orchestrator.
