# T-032: Jellyfin discovery collections

- Goal: G3
- Agent: Antigravity
- Oracle: cargo test --offline -p yaai-jellyfin-source and scoped Clippy
- Attempts: 1/3
- Depends on: none
- Children: none

## Objective

Expose public Jellyfin client calls recent_video(cursor), watched(cursor), music(cursor), with the same cursor, auth and result types as recent(cursor). Keep recent intact. Recent video should contain recently added playable movies and episodes. Watched should contain watched movies and episodes sorted by recent playback. Music should contain recently added audio tracks. Consult vendor/jellyfin, limit exact route/query tests to fixtures and offline transport. Preserve identity metadata, safe paging and origin rules.

## Done when

- [x] Typed API with tests, private identity, no network.
- [x] Spec updated, offline oracle clean, self-review complete.

## Notes / evidence

May write packages/jellyfin-source/src/{catalogue,lib}.rs, docs/specs/jellyfin-source.spec.md and this task log only. No other edits, network, credentials, browser, device or commits.

### Attempt 1

- Updated `docs/specs/jellyfin-source.spec.md` (`#discovery-collections` and `#accepted-couplings`) against `vendor/jellyfin` (`ItemsController`, `ItemFilter.IsPlayed`, `ItemSortBy.DatePlayed`, `LocationType.Virtual`, `BaseItemDto.IsPlaceHolder`, `UserItemDataDto.Played`).
- Added `Jellyfin::recent_video`, `Jellyfin::watched` and `Jellyfin::music` in `packages/jellyfin-source/src/catalogue.rs` (keeping `recent` intact) with `RowFilter`, `Location`, and streaming `RawUserData` decoding so unplayable/wrong-kind/unplayed/conflicting rows are filtered after raw cursor advancement without changing `Item` or weakening identity/origin rules.
- Added offline fixture tests in `packages/jellyfin-source/src/lib.rs` covering exact routes/queries/headers, raw cursor advancement, duplicate-key `UserData.Played` and `ProviderIds` handling, audio album artwork origin rules, and paging/error bounds.
- Self-review (`yaai-code-review`, mode `changes`): No findings against `rust.rules`, `rust-errors.rules`, `module-design.rules`, `data-boundaries.rules`, `security.rules`, `testing.rules`. Checked `BP-RUST-001..063`, `BP-MOD-005..016`, `BP-DATA-001..032`, `BP-SEC-017..019`, `BP-TEST-001..027`.
- Verified: `cargo fmt -p yaai-jellyfin-source -- --check`, `cargo clippy --offline -p yaai-jellyfin-source --all-targets -- -D warnings`, `RUSTDOCFLAGS="-D warnings" cargo doc --offline -p yaai-jellyfin-source --no-deps --document-private-items`, `cargo test --offline -p yaai-jellyfin-source`, `bin/doc-links check`.

### Validation 2026-12-12 Claude Opus 5.5 attempt 1 PASS

45eef68. Offline tests 43/43, Clippy, fmt and links passed. Checked exact routes, filters, original recent query, raw cursor paging, private conflict detection and rejection of ambiguous Played fields. Live merged episodes checked by parent. No blocking gaps.
