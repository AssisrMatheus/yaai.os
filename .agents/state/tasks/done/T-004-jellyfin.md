# T-004: jellyfin

- Goal: G3
- Agent: jellyfin worker
- Oracle: cargo test and clippy for owned package, inspect real implementation and deterministic edge tests
- Attempts: 1/3
- Depends on: none
- Children: none

## Objective

Real jellyfin HTTP adapter for login, library paging, search, resume and direct playback metadata. Test wire responses, pagination and errors without leaking tokens. Own packages/jellyfin-source and docs/specs/jellyfin-source.spec.md.

## Done when

- [x] Objective covered by deterministic tests and governing spec
- [x] Scoped checks and self-review pass

## Notes / evidence

Parent T-003 owns workspace registration, lockfile, spec index, live checks and integration. Follow docs/architecture/layers.md. No hardware, server, credentials or browser access.

## Questions

None pending.

## Attempt log

2026-12-12 worker Codex Astra medium, attempt 1. Reproduce vendor controller contracts with one authenticated blocking client. Use same-origin static streams to keep credentials in headers and exclude burn-in. Exercise HTTP requests and mapped results with offline fixtures.

2026-12-12 attempt 1 continued. Changed `packages/jellyfin-source/{Cargo.toml,package.json,README.md,src/lib.rs,src/catalogue.rs,src/playback.rs}` and `docs/specs/jellyfin-source.spec.md`. Followed architecture/layers and the Jellyfin controllers in vendor. Rustls with reqwest 0.12.28 (MIT/Apache-2.0, Rust 1.64) supports the shared portable blocking transport for TV and Plex without a native curl library. All traffic stays on a worker. The public API includes login, restore, libraries, children, recent, search, resume and playback.

- `cargo test --locked -p yaai-jellyfin-source` exited 0, 8 passed. Evidence in `packages/jellyfin-source/src/lib.rs` tests. Offline fixtures inspect assembled requests and inject responses without sockets.
- `cargo clippy --locked -p yaai-jellyfin-source --all-targets -- -D warnings`, `cargo check --locked -p yaai-jellyfin-source --all-targets`, `cargo fmt -p yaai-jellyfin-source -- --check`, `RUSTDOCFLAGS='-D warnings' cargo doc --locked -p yaai-jellyfin-source --no-deps --document-private-items`, `bin/doc-links check docs/specs/jellyfin-source.spec.md packages/jellyfin-source` and `pnpm exec oxfmt --check packages/jellyfin-source/package.json packages/jellyfin-source/README.md docs/specs/jellyfin-source.spec.md` exited 0 after fixes.
- Self-review of owned files against Rust, errors, ownership, modules, layers, boundaries, security, testing, dependencies and organisation. BP-RUST-059 and BP-DATA-001 (100) fixed in Server::new. The URL parser accepted `https:///media.invalid` as a host. Regression test failed before rejecting empty authorities, backslashes and control characters. BP-SEC-019 and BP-RUST-056 require removing foreign error detail that can expose credentials. No unresolved findings in owned files.
- `bin/lint packages/jellyfin-source` reported 17 shared lockfile and TV findings including BP-DEPS-012 for reqwest via base64 0.22 vs hyper-util 0.23, Windows dependencies, ISC untrusted and CDLA-Permissive-2.0 webpki-roots. T-003 acknowledged ownership and requested retaining rustls. Next steps are the shared gate, fresh validation and live integration under T-003. No real credentials, server, hardware or browser used.

### Validation 2026-12-12, Codex Astra, PASS

Eight Jellyfin login, browse, paging, resume, search and playback metadata tests. Independent scoped Cargo tests and Clippy passed. No blocking scoped findings. Live integration belongs to T-003. Shared cleanup at idle boundary, target/debug 2848708 KiB retained.
