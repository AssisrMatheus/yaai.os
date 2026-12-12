# T-040: Independent paired TLS loopback tests

- Goal: G3
- Agent: Codex Astra
- Oracle: cargo test --offline -p yaai-youtube-source paired, scoped Clippy
- Attempts: 1/3
- Depends on: T-039
- Children: none

## Objective

Exercise the Android-only paired TV exchange transport from host Rust unit tests. Build disposable CA, server and client identities in memory with openssl crate (already locked), no static keys or external calls. Use local loopback only, verified TLS 1.3 including required client cert. Check HTTP status and token endpoint, success body, reject wrong root, wrong server name, wrong client, redirects and oversized body. Keep tests deterministic with no private configuration, bounded timeouts. Read parent API in android.rs and lib.rs. Test YouTubeClient::paired and private token dispatch. Parent adding openssl dev-dependency and module declaration in android.rs plus rewriting exchange internals. You own only packages/youtube-source/src/android/paired_tests.rs and this log. No edits to other files. No commits, cleanup, device, external network, browser, real credentials or delegation.

## Done when

- [x] Tests exercise the live TLS transport with isolated test identities. Offline oracle and review.

### 2026-12-12 · Codex GPT-6.3 Astra · Implementer · Attempt 1/3

- Inbox empty. Added `packages/youtube-source/src/android/paired_tests.rs` with disposable in-memory P-256 identities, five-second loopback accept and I/O timeouts and scoped joins. No private files, remote requests, or production edits.
- Exercised `YouTubeClient::paired` and token dispatch for refresh and device polling. Checked POST path, authority, JSON fields, absence of bearer and cookies, TLS version and client certificate. Covered 200/400/428, wrong CA, wrong IP SAN, other household client, TLS 1.2, 307 and 65,536 vs 65,537 decoded bytes.
- `cargo test --offline -p yaai-youtube-source paired` passed 4/4 with ten further runs clean. `cargo test --offline -p yaai-youtube-source --quiet` passed 99/99. `cargo fmt -p yaai-youtube-source -- --check`, `RUSTDOCFLAGS="-D warnings" cargo doc --offline -p yaai-youtube-source --no-deps --document-private-items` and `bin/doc-links check` exited 0.
- `yaai-code-review` changes mode against Rust, errors, ownership, async, module design, data boundaries, security and testing. Fixed BP-TEST-007/016 by giving the 307 a complete response and checking a dedicated listener's backlog for any replay attempt. The original status-only check could miss a client that made a second connection. Zero findings open in the tests.
- `cargo clippy --offline -p yaai-youtube-source --all-targets -- -D warnings` exited 101 only at parent-owned `android/paired.rs:157` (arithmetic_side_effects). Parent notified. Recheck after that fix, then independently validate against `docs/specs/television-oauth.spec.md#device`.
- After parent transport update the same scoped Clippy command exited 0, paired tests passed 4/4, full source tests passed 99/99, formatting and doc-links passed. Ready for independent validation.

### Validation 2026-12-12 Claude Opus 5.5 attempt 1 PASS

360087a plus 9c3b2d1 worktree. Four paired tests passed six times, full package 99/99, Clippy, fmt and doc-links clean. Verified exact IP, dedicated CA, mutual TLS 1.3, refusal of redirects and 65537 bytes. Deadline inspected only. Parent confirmed ARMv7 build, private server service active and signed YouTube cold start. Clarified leaf certificate comment. Shared debug 20802588 KiB retained.
