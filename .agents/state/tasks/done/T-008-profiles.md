# T-008: profiles

- Goal: G3
- Agent: profiles worker
- Oracle: cargo test and clippy for owned package, inspect real implementation and deterministic edge tests
- Attempts: 1/3
- Depends on: none
- Children: none

## Objective

Implement portable Diesel device profile and per-profile queue persistence with safe migrations. Test restart, wrong-profile protection and isolation. Own packages/profile-store and docs/specs/profile-store.spec.md. Reuse T-006 snapshots.

## Done when

- [x] Objective covered by deterministic tests and governing spec
- [x] Scoped checks and self-review pass

## Notes / evidence

Parent T-003 owns workspace registration, lockfile, spec index, live checks and integration. Follow docs/architecture/layers.md. No hardware, server, credentials or browser access.

## Questions

None pending.

## Attempt log

2026-12-12 attempt 1, profiles worker, Codex Astra medium. One row per profile, atomically update complete snapshots and bounded search history. Check durability through independent connections and inspect schema and queries against BP-STORE.

Changed `packages/profile-store/` including its manifests, README, build script, migration and Rust repository and tests, `docs/specs/profile-store.spec.md` and this log. T-003 registered the package and updated both locks. No new third-party dependency family. Reused bundled SQLite with Diesel RETURNING for single-statement creation.

Attempt 1 evidence on 2026-12-12, final commands exited 0. Fixed initial Clippy diagnostics for schema docs, error matching and empty assertions, then formatted package.json.

- `cargo test --locked -p yaai-profile-store` ran 7 tests, zero failures or ignored. See `packages/profile-store/src/lib.rs` for disposable real SQLite files, independent reopens, preserved pre-existing rows, owner permissions, validation, missing IDs, wrong-profile reads and writes, malformed history, failed queue entries, full u64 occurrence and source IDs, search eviction and clear.
- `cargo fmt -p yaai-profile-store -- --check`, `cargo check --locked -p yaai-profile-store --all-targets`, `cargo clippy --locked -p yaai-profile-store --all-targets -- -D warnings`, `RUSTDOCFLAGS="-D warnings" cargo doc --locked -p yaai-profile-store --no-deps --document-private-items`.
- `pnpm exec oxfmt --check packages/profile-store docs/specs/profile-store.spec.md`, `bin/lint packages/profile-store`, `bin/doc-links check docs/`, `bin/doc-links check packages/profile-store` and `bin/doc-links refs docs/specs/profile-store.spec.md` all clean.

Changes review covered rust, rust-errors, rust-ownership, testing, module-design, code-organization, security, dependencies, layers and data-boundaries. Checked BP-RUST-002/044–049/059/064, BP-TEST-006/007/013, BP-MOD-003/010, BP-ORG-004, BP-SEC-012/019, BP-DEPS-001/006/014, BP-LAYER-002, BP-DATA-002/015/037. Data review against Device storage, Queue and Searches, BP-STORE-001–034, found no outstanding deviations. The single worker accepts an injected connection. No contended writers or hot queries. The permanent table uses an integer primary key and all per-profile reads use equality on it. Queue writes replace one complete document and history edits share the immediate transaction handle. Zero open findings.

Ready for independent validation. T-003 owns Android linkage, worker integration and hardware verification. The 20-search bound limits the per-profile history read and rewrite.

### Validation 2026-12-12, Codex Astra, PASS

Seven profile-store SQLite tests including restart, isolation and invalid snapshots. Independent scoped Cargo tests and Clippy passed. No blocking scoped findings. Live integration belongs to T-003. Shared cleanup at idle boundary, target/debug 2848708 KiB retained.
