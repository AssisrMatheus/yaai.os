# T-014: accounts

- Goal: G3
- Agent: Codex Astra medium
- Oracle: cargo test -p yaai-profile-store and cargo clippy -p yaai-profile-store --all-targets -- -D warnings
- Attempts: 1/3
- Depends on: none
- Children: none

## Objective

Persist and remove provider grants independently for each profile in Rust, with migrations, restart, redaction and isolation tests. Never store client secrets or temporary access tokens.

## Done when

- [x] Persist and remove provider grants independently for each profile in Rust, with migrations, restart, redaction and isolation tests. Never store client secrets or temporary access tokens.
- [x] Applicable regression checks and docs are current

## Notes / evidence

- Write scope and exclusions: packages/profile-store/ and docs/specs/profile-store.spec.md. No device, server, credentials, browser or commits.
- Governing references: docs/architecture/layers.md and assigned spec.
- Evidence and artifact locations:

## Questions

Append dated questions, options, recommendations and answers.

## Attempt log

Append attempts, validations, escalations and closure per docs/agents.md.

### 2026-12-12 attempt 1 — Codex GPT-6 implementation

Extend the spec, add per-provider tables and typed operations, verify with disposable device stores and the oracle above. Keep existing device-wide rows separate because their profile ownership is unknown.

- Changed `docs/specs/profile-store.spec.md` (Provider grants), `packages/profile-store/README.md`, `src/lib.rs`, `src/grants.rs` and migration `20261212000001_provider_grants/{up,down}.sql` within that package. Decisions follow device-store Authorization and architecture/layers. Persist Plex machine choice and rediscover server tokens. Preserve Jellyfin server prefix and user. Scope YouTube refresh tokens by OAuth client.
- `cargo test -p yaai-profile-store` exited 0 with 11 passing. Evidence in `packages/profile-store/src/grants.rs` covers upgrade, corruption, failed rotation and retry, restarts, isolation, idempotent removal, redaction and invalid inputs. `cargo clippy -p yaai-profile-store --all-targets -- -D warnings` exited 0 after marking the YouTube name as code in rustdoc.
- `cargo fmt -p yaai-profile-store -- --check`, `cargo check --locked -p yaai-profile-store --all-targets`, `RUSTDOCFLAGS="-D warnings" cargo doc --locked -p yaai-profile-store --no-deps --document-private-items`, `bin/doc-links check`, `pnpm exec oxfmt --check docs/specs/profile-store.spec.md packages/profile-store/README.md` all exited 0.
- `cargo check --locked -p yaai-profile-store --target armv7-linux-androideabi` initially lacked the C compiler for bundled SQLite. Exited 0 using NDK 27.2.12479018 in `$HOME/.cache/yaai-render-spikes/sdk/ndk` with its Linux x86_64 LLVM bin on PATH, ANDROID_NDK_ROOT, CC_armv7_linux_androideabi and CARGO_TARGET_ARMV7_LINUX_ANDROIDEABI_LINKER set to use armv7a-linux-androideabi30-clang and AR_armv7_linux_androideabi=llvm-ar.
- Changes review and data review found no open issues against Rust, errors, ownership, module design, testing, layers, code organization, security, data boundaries and data store. Checked BP-RUST-002/044/049/056/064, BP-MOD-006, BP-TEST-006/007, BP-LAYER-002, BP-ORG-001, BP-SEC-012/019, BP-DATA-019/036 and BP-STORE-001–034. Indexed primary keys cover references, upserts replace one grant atomically, profile rows are permanent, and restore is a cold operation.
- Next step is independent validation. Checks scoped to the package with synthetic credentials only. No app integration, device or live sign-in tested.

### Validation 2026-12-12, Claude Opus 5.5, attempt 1, PASS

d90a3dc. 11 tests, clippy, formatting passed. Reopening, rotation, removal and malformed rows checked independently. Profile deletion and down migration unexercised. Single database worker required. Debug build retained at 3526188 KiB.
