# T-031: Plex recent and music collections

- Goal: G3
- Agent: Codex
- Oracle: cargo test --offline -p yaai-plex-source, scoped Clippy with -D warnings, fmt, doc-links
- Attempts: 1/3
- Depends on: none
- Children: none

## Objective

Expose PlexServerClient::recent(offset: u32), ::watched(offset: u32), ::music(offset: u32), each -> Result<Page,PlexError>. Use supported Plex listing routes and original paging, identity, artwork and playable keys, request external IDs. Handle errors and malformed rows, preserve old callers. Recent should contain recently added playable movies/episodes. Watched should contain recently watched playable movies/episodes. Music should be recently added audio tracks. Consult vendor/Rivulet for relevant reference. No live requests. If server support uncertain report the exact assumption to parent.

## Done when

- [x] Typed API, truthful failure behaviour, identity isolation and offline tests.
- [x] Spec updated, oracle clean, self-review completed.

## Notes / evidence

May write packages/plex-source/src/server.rs, src/server/tests.rs, src/wire.rs and tests/fixtures/discovery* under that package, docs/specs/plex-source.spec.md and this task log only. No other edits, network, devices, auth, browsers or commits.

### Attempt 1 · 2026-12-12 · implementer · OpenAI Codex GPT-6

Plan — document typed listings, reuse the existing page reader, test against fake transport and review. Use Moonfin's cross-library type filter for playable kinds and Rivulet's paired paging controls to keep a single server cursor.

- Changed `docs/specs/plex-source.spec.md`, `packages/plex-source/src/server.rs`, `packages/plex-source/src/server/tests.rs` and this log. No wire changes. Filter after paging so malformed or unexpected rows still advance the cursor. Watched requires positive view count, matching the existing item model.
- Offline evidence in the two `discovery_` tests in `packages/plex-source/src/server/tests.rs`. Six raw rows from offset 5 advanced all three lists to 11. The track retained its artwork and no video ID. Rejection, transport failure and offset mismatch remained distinct errors.
- Exit 0 for `cargo test --offline -p yaai-plex-source` (27 passed), `cargo fmt -p yaai-plex-source -- --check`, `cargo clippy --offline -p yaai-plex-source --all-targets -- -D warnings`, `cargo check --offline -p yaai-plex-source --all-targets`, `RUSTDOCFLAGS="-D warnings" cargo doc --offline -p yaai-plex-source --no-deps --document-private-items`, `bin/doc-links check docs/`, `bin/doc-links check`, `bin/doc-links refs docs/specs/plex-source.spec.md` and `git diff --check -- packages/plex-source docs/specs/plex-source.spec.md`.
- Self-review (changes) against rust, rust-errors, rust-ownership, module-design, data-boundaries and testing. Checked BP-RUST-028/031/048/059/064, BP-MOD-005/006/016/024, BP-DATA-013/015/018/019/032, BP-TEST-002/006/007/013/014/016. No open findings. Kept the existing raw u32 row index as required by the task for all Page callers (BP-RUST-009).
- Parent reported successful live route checks. Next step is independent validation and integration by the parent.

### Validation 2026-12-12 Antigravity Gemini 4 Neon High attempt 1 PASS

aa034e3. Independent offline 27 tests, Clippy, fmt, rustdoc, links and diff passed. Confirmed route types and sorts, GUID scope, raw cursor advancement, malformed rows and error classification. Parent confirmed live route totals. Keep paging on empty filtered pages.
