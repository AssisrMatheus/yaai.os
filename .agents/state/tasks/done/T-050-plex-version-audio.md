# T-050: Plex audio compatibility for a specific version

- Goal: G3
- Agent: Codex Astra
- Oracle: cargo test --offline -p yaai-plex-source, scoped all-target Clippy -D warnings, fmt, doc-links
- Attempts: 1/3
- Depends on: T-048
- Children: none

## Objective

Implement PlexServerClient::alternative_for_file(&self,item:&ItemKey, session:&str, delivery:Delivery, file:&str)->Result<String,PlexError>. file is DirectPlay.url (full direct URL). Resolve the exact part again from fresh metadata by full safe URL match to a first part. Use the true raw mediaIndex and require the decision to identify that exact Plex part by id. Keep existing alternative() and safeguards. Fail closed if absent or changed. No new deps.

## Done when

- [x] Tests for reordered files, stale locator, incorrect returned part, valid alternate playlist and cleanup.
- [x] Spec, oracle and self-review pass.

## Notes / evidence

May write packages/plex-source/src/, docs/specs/plex-source.spec.md and this task. Offline. No device, network, browser, commits, cleanup or other files.

## Questions

None.

## Attempt log

### 2026-12-12 · 1 · implementation · Codex Astra

Document the file-specific API. Re-resolve the direct URL before negotiation and verify the part ID afterwards because media order can change between requests. Exercise both boundaries with the scripted transport.

Changed `docs/specs/plex-source.spec.md` and `packages/plex-source/src/{wire.rs,server/alternative.rs,server/alternative/tests.rs}`. The scripted transport verifies a selected file moving to raw index 2, matching the playlist query and profile, refusal before decision for stale, foreign, later-part and unidentified locators, and exactly one stop for incorrect, malformed or absent decision IDs even when stop fails.

- `cargo test --offline -p yaai-plex-source` exited 0 with 55 passed, 0 failed, 0 ignored.
- `cargo clippy --offline -p yaai-plex-source --all-targets -- -D warnings`, `cargo fmt -p yaai-plex-source -- --check`, `RUSTDOCFLAGS="-D warnings" cargo doc --offline -p yaai-plex-source --no-deps --document-private-items`, `bin/doc-links check docs/` and `bin/doc-links check` all exited 0.
- Self-review in changes mode covered Rust, errors, ownership, module design, data boundaries, security and testing. Fixed BP-RUST-002 with a validated PartId and BP-MOD-016 by recording the numeric ID coupling. Checked BP-RUST-048/059, BP-DATA-015, BP-SEC-016/019, BP-TEST-002/007/016 and both playback invariants. Zero open findings.
- Ready for independent validation. The parent owns live verification of numeric part IDs and playback.

### Validation 2026-12-12, Codex Astra, attempt 1 PASS offline

b2b125c 55 tests, raw media order, locator and ID guard, exactly one cleanup. Live decision 1001 returned the matching part ID as a decimal string. Number-only matching rejected it before start. A separate sibling-row hypothesis failed on Shield and was discarded. Red work/g3-idred95, f3dd4bc exact decimal comparison and wrong-value tests, 56 passed. Physical evidence in T-003.

### Validation 2026-12-12, Codex Astra, decimal refinement PASS

f3dd4bc offline 56/56, scoped Clippy, format, links clean. Confirmed on device with exact part, copied picture, AAC and HTTP 200 stop.
