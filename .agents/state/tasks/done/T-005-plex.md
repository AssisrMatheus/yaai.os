# T-005: plex

- Goal: G3
- Agent: plex worker
- Oracle: cargo test and clippy for owned package, inspect real implementation and deterministic edge tests
- Attempts: 3/3
- Depends on: none
- Children: none

## Objective

Real plex HTTP adapter for login, library paging, search, resume and direct playback metadata. Test wire responses, pagination and errors without leaking tokens. Own packages/plex-source and docs/specs/plex-source.spec.md.

## Done when

- [x] Objective covered by deterministic tests and governing spec
- [x] Scoped checks and self-review pass

## Notes / evidence

Parent T-003 owns workspace registration, lockfile, spec index, live checks and integration. Follow docs/architecture/layers.md. No hardware, server, credentials or browser access.

## Questions

None pending.

## Attempt log

2026-12-12 implementation worker (Claude Opus 5.5), attempt 1. Approach: docs-first spec `docs/specs/plex-source.spec.md`, then portable crate `yaai-plex-source` (reqwest 0.12 blocking + rustls/webpki roots, https only, no redirects, 15 s / 4 MiB, probe 4 s) behind a public `Transport` port so tests run offline with a scripted fake. Real PIN create/poll, plex.tv resources with local/remote/relay ordering, `/identity` probe selection without token, sections, paged `all` and `children` (50 rows, raw-row advance, totalSize stop, offset mismatch rejected), `/hubs/search` minus `reason` rows, continue watching, `/:/timeline` reports clamped to duration, direct play from `/library/parts/` with text-only subtitles (INV-PLAYBACK-001) and SDR/HDR10/HLG/DV. Tokens only in `X-Plex-Token`; Debug redacts tokens, PIN code and response bodies. Upstream read for shape: Moonfin b01c250 `server_plex`, `plex_tv_service.dart`.
Changed: `packages/plex-source/` (Cargo.toml, package.json, README.md, src/{lib,account,server,transport,wire}.rs, src/server/tests.rs, tests/fixtures/*.json), `docs/specs/plex-source.spec.md`.
Oracle: root manifest untouched, so checks ran in ignored scratch workspace `work/plex-check` (copy of root workspace lints/clippy/rustfmt/toolchain with only this member): `cargo fmt --check` ok; `cargo clippy -p yaai-plex-source --all-targets -- -D warnings` 0 findings; `cargo test -p yaai-plex-source` 21 passed; `cargo doc -D warnings` clean; `bin/doc-links check docs/specs/plex-source.spec.md` ok. `bin/lint packages/plex-source` on the root lockfile: cargo-deny rejects licences of ring, rustls-webpki, untrusted (ISC) and webpki-roots (CDLA-Permissive-2.0), shared with jellyfin-source, plus pre-existing duplicates.
Self-review: fixed BP-RUST-019 (macros replaced by plain types), BP-RUST-008 (named key and stream limits), secret-bearing Debug for Response and PinCode, BP-TEST-009 test name, spec drift. Justified: BP-SEC-010 wrong-CA test needs a local TLS server and dev-dependencies, deferred to parent integration; BP-RUST-063/INV-LOGGING-001 logging absent because the workspace has no shared logger crate yet (siblings likewise).
Next (parent T-003): register `packages/plex-source` workspace member, update lockfile, add spec row to `docs/specs/SKILL.md`, add cargo-deny licence exceptions in `packages/lints/cargo-deny.toml`, rerun checks in the real workspace, live PIN/server checks.

### Validation 2026-12-12 Codex Astra attempt 1 FAIL

Fresh review vs c8775ec found missing ownership check, normalization of controls in paths and identity, and progress beyond a zero duration. The 21 passing tests missed these inputs.

### Attempt 2, 2026-12-12 Codex Astra

Reject missing or false ownership, validate controls before normalization, recheck the normalized part prefix and clamp progress including zero. Regression inputs in account fixtures and server and identity tests. cargo test -p yaai-plex-source passed 22, cargo clippy -p yaai-plex-source --all-targets -- -D warnings passed. Changed TLS to native-tls with vendored Android OpenSSL and verified platform roots. No account or hardware exercised in this scope.

### Validation 2026-12-12 Codex Astra attempt 2 FAIL

BP-TEST-005. Tab traversal was the second part of an already rejected version. Only the first part of each version is inspected.

### Attempt 3, 2026-12-12 Codex Astra

Move the tab traversal into a separate media version. Run cargo test --locked -p yaai-plex-source with both normalization guards removed temporarily, then again with them restored. See work/plex-red and work/plex-green.
Before guards, direct_play_rejects_items_without_a_safe_part failed and 21 passed. After restoration all 22 passed.

### Validation 2026-12-12, Codex Astra, PASS

22 Plex tests, including independent malformed-path regression and owner checks. See f171363. Other negative fixtures also lack ownership, so isolate these cases in future fixture work. Independent scoped Cargo tests and Clippy passed. No blocking scoped findings. Live integration belongs to T-003. Shared cleanup at idle boundary, target/debug 2848708 KiB retained.
