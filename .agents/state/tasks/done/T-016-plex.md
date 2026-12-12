# T-016: plex

- Goal: G3
- Agent: TV library plex
- Oracle: cargo test -p yaai-tv library::plex and cargo clippy -p yaai-tv --all-targets -- -D warnings
- Attempts: 2/3
- Depends on: none
- Children: none

## Objective

Implement plex session for the TV worker using existing adapter and profile store.

## Done when

- [x] Restore, pairing, list, open, search, paging, back, stream plans and grant isolation covered by offline tests and review.
- [x] Applicable regression checks and docs are current

## Notes / evidence

- Write scope and exclusions: apps/tv/src/library/plex.rs and assigned log. No device, real accounts, server, credentials, browser or commits.
- Governing references: docs/specs/tv-library.spec.md and plex-source.spec.md
- Evidence and artifact locations:

## Questions

Append dated questions, options, recommendations and answers.

## Attempt log

Append attempts, validations, escalations and closure per docs/agents.md.

### 2026-12-12 attempt 1 · TV library Plex · OpenAI GPT-6

Implement the typed session in `apps/tv/src/library/plex.rs`. Exercise the existing Plex adapter through a scripted offline transport and a disposable profile store. Keep page cursors server-scoped and save grants before entering the library. Oracle as above.

- Evidence in `apps/tv/src/library/plex.rs` unit tests. `cargo test -p yaai-tv library::plex` exited 0 with 5 passed. `cargo test -p yaai-tv` exited 0 with 7 passed. `cargo clippy -p yaai-tv --all-targets -- -D warnings` exited 0 after borrowing requests and separating fixture assertions from fallible transport calls.
- `rustfmt --edition 2024 --check apps/tv/src/library/plex.rs`, `bin/doc-links check` and `RUSTDOCFLAGS="-D warnings" cargo doc -p yaai-tv --no-deps --document-private-items` exited 0. `cargo fmt --all -- --check` flagged only concurrent T-017's empty jellyfin.rs. Recheck workspace gates after integration.
- Code review (changes) against Rust, Rust errors and ownership, module design, security, data boundaries, data store and testing. BP-RUST-046 and BP-TEST-007, confidence 100, fixed a retry after successful PIN redemption followed by failed discovery. A repeated Poll now uses the durable grant instead of an exhausted PIN. BP-DATA-019, confidence 100, kept the previous collection on failed rediscovery of an active machine. Two fixed, zero open. Data review against profile-store.spec.md Provider grants, BP-STORE-001/003/020/031 and BP-SEC-019 found no open issues. No schema changes.
- Selected server is verified before saving its machine ID. Initial restore offers available servers when the saved machine is unavailable. Back restores focus, More selects the first appended row. Active ItemKey stays on the verified server for later progress reporting. Next step is independent validation and integration. No device or live account checks.

### Validation 2026-12-12, Antigravity Neon, attempt 1, BLOCKED

Concurrent Jellyfin compilation prevented full checks. Cancel could drop a ready account, Back could trap an unsaved account. Missing offline restore, Root, machine save and stop coverage.

### Attempt 2, 2026-12-12, Astra

Keep durable and unsaved state on exit, discard the active key on stop even on transport failure. Added scripted regression coverage. All six Plex tests and TV host and ARM library Clippy passed. Ready for independent recheck.

### Validation 2026-12-12, Antigravity Neon, attempt 2, PASS

f7bae1f and staged library boundary. Six Plex tests, 19 TV tests, Clippy, rustfmt, doc-links and rustdoc passed independently. Confirmed state retention, stop retirement and coverage gaps resolved. Orchestrator also passed ARM library Clippy with NDK environment.
