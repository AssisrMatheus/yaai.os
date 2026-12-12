# T-028: Shared YouTube community services

- Goal: G3
- Agent: Codex
- Oracle: cargo test --offline -p yaai-youtube-source and cargo check --offline -p yaai-native plus scoped Clippy
- Attempts: 1/3
- Depends on: none
- Children: none

## Objective

Move existing SponsorBlock and DeArrow logic into the reusable Rust YouTube adapter. Retain desktop callers and expose Android-compatible lookup, thumbnail and skip APIs. Preserve cancellation, origin, credential and response limits.

## Done when

- [x] Desktop uses shared implementation. Android uses existing platform HTTPS transport or reqwest, with tests for policy and segment decisions.
- [x] Offline checks, docs and self-review.

## Notes / evidence

May write packages/youtube-source/src/{lib.rs,community.rs,community/}, packages/youtube-source/Cargo.toml, Cargo.lock for existing SHA dependency only, apps/native/src/playback.rs and playback/{sponsorblock,dearrow,http}.rs, docs/specs/{youtube-source,gpui-adapter}.spec.md community sections and this log. No other edits, network, device, auth, browsers or commits.

## 2026-12-12 attempt 1 · implementation · OpenAI Codex GPT-6

Move the desktop modules and offline fixtures into youtube-source, retain desktop curl and add Android reqwest. Share the selection and skip policy so the players agree.

Orchestrator extended scope to apps/native/Cargo.toml and Cargo.lock to drop desktop-only direct imports and use already locked Tokio for Android cancellation.

Changed the paths above. The shared community module exposes branding, thumbnail, segments, Skipper and video_id. Desktop calls these directly. Android uses an isolated native TLS reqwest client and polls cancellation while the request is pending. No additional crates entered the lockfile.

Evidence from the workspace root, with CARGO_NET_OFFLINE=true. Each final command exited 0.

- `cargo test --offline -p yaai-youtube-source -q` passed 70 tests, including Android wire policy, cumulative response limits, canonical frame URLs and once-per-session skips.
- `cargo check --offline -p yaai-native`, `cargo clippy --offline -p yaai-youtube-source -p yaai-native --all-targets -- -D warnings` and `cargo fmt -p yaai-youtube-source -p yaai-native -- --check` passed.
- `RUSTDOCFLAGS='-D warnings' cargo doc --offline --no-deps -p yaai-youtube-source` first rejected a link to private MINIMUM_SEGMENT. Reworded the public unit contract and reran successfully.
- `bin/doc-links check docs/` and `bin/doc-links check` found zero issues. Scoped `git diff --check` passed.

Self-review in changes mode against Rust, errors, ownership, async, module design, data boundaries, security, testing, dependencies and code organization. BP-SEC-017 and BP-RUST-062 (confidence 100) fixed in community/dearrow.rs. The previous `url.origin().ascii_serialization()` check normalized an explicit default port and allowed arbitrary query fields. Validate the exact frame address before parsing and pin both cases offline. Checked BP-RUST-029/089/091, BP-MOD-007, BP-DATA-001, BP-TEST-013, BP-DEPS-007/014 and BP-ORG-012. Zero open findings.

Next step is independent validation. Android compilation and device checks belong to the orchestrator. No external requests or device checks ran here.

### Validation 2026-12-12 Antigravity Neon attempt 1 PASS

a729cc9. 70 adapter tests, native check, 9 native tests passing with 2 ignored, scoped Clippy, fmt, rustdoc and doc links passed. Prefix privacy, TLS, deadline, cancellation and desktop parity verified independently. Parent addressed BP-RUST-045 and invalid-ID coverage e76c83e. 71 tests and Clippy clean. ARMv7 build passed. Shared debug 8,380,712 KiB. TV feature integration remains T-003.
