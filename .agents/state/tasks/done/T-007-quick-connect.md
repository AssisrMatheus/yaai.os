# T-007: quick-connect

- Goal: G3
- Agent: quick-connect worker
- Oracle: cargo test and clippy for owned package, inspect real implementation and deterministic edge tests
- Attempts: 1/3
- Depends on: none
- Children: none

## Objective

Jellyfin Quick Connect initiate, poll and exchange into real session with safe errors. Test pending, denied, expiry, success and secret redaction. Own packages/jellyfin-source/src and docs/specs/jellyfin-source.spec.md.

## Done when

- [x] Objective covered by deterministic tests and governing spec
- [x] Scoped checks and self-review pass

## Notes / evidence

Parent T-003 owns workspace registration, lockfile, spec index, live checks and integration. Follow docs/architecture/layers.md. No hardware, server, credentials or browser access.

## Questions

None pending.

## Attempt log

2026-12-12 worker Codex Astra medium attempt 1. Follow QuickConnectManager and UserController. Poll by POSTing the Secret in JSON to the exchange operation so no secret reaches query logs. Interpret 404 as pending within the manager's ten-minute challenge lifetime. Test with offline fixtures and caller-supplied elapsed duration.

2026-12-12 attempt 1 continued. Changed `packages/jellyfin-source/src/{lib,quick_connect}.rs` and `docs/specs/jellyfin-source.spec.md`. The challenge keeps the secret on the worker and reuses the password session decoder after approval. Jellyfin's QuickConnectManager throws ResourceNotFoundException until authorization, mapped to 404 by ExceptionMiddleware. A lost challenge also looks pending until the local timeout.

- `cargo test --offline --locked -p yaai-jellyfin-source` exited 0, 13 passed including five pairing tests in `src/quick_connect.rs`. Checked initial denial, malformed codes, redaction, pending, expiry before dispatch, denied exchange, server failure, bad response and successful session.
- `cargo clippy --offline --locked -p yaai-jellyfin-source --all-targets -- -D warnings`, `cargo fmt -p yaai-jellyfin-source -- --check`, `RUSTDOCFLAGS='-D warnings' cargo doc --offline --locked -p yaai-jellyfin-source --no-deps --document-private-items`, `bin/doc-links check docs/specs/jellyfin-source.spec.md packages/jellyfin-source` and `pnpm exec oxfmt --check docs/specs/jellyfin-source.spec.md` exited 0.
- Self-review on scoped files against Rust, errors, ownership, security, modules, data boundaries, layers and testing. No open findings. Checked BP-RUST-044/046/056/059/064/075, BP-SEC-013/019, BP-MOD-003/016, BP-DATA-019/022, BP-LAYER-002 and BP-TEST-006/007/013. T-003 owns live checks, dependency changes, integration and independent validation. No network or hardware used.

### Validation 2026-12-12, Codex Astra, PASS

Five Quick Connect tests. Verified expiry and 404 interpretation against upstream. Independent scoped Cargo tests and Clippy passed. No blocking scoped findings. Live integration belongs to T-003. Shared cleanup at idle boundary, target/debug 2848708 KiB retained.
