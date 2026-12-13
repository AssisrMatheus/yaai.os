# T-071: TV profile identity storage

- Goal: G3
- Agent: Rust worker
- Oracle: cargo test for profile store and yaai-tv
- Attempts: 1/3
- Depends on: none
- Children: none

## Objective

Persist profile identity and expose it through the TV bridge.

## Done when

- [x] Old preferences load, avatar and expanded palette round-trip and appear in profile lists. Rename affects only the active ID.
- [x] Specs, tests and checks cover the change.

## Notes / evidence

Rust store and TV bridge, their specs and history only. See profile-store and tv-library.

## Questions

None.

## Attempt log

### 2026-12-12 · Attempt 1 · Rust worker · Codex GPT-6

Updated the profile-store and tv-library specs and profile-store history, packages/profile-store/src/{lib,preferences}.rs and apps/tv/src/library/bridge.rs. Preferences JSON adds a bounded emoji index and nine color keys without a schema change. One typed query fetches all picker identities. Each row keeps its own decode result so a damaged profile cannot hide the others. Rename reuses the active viewer guard and existing atomic name update.

- `cargo test -q -p yaai-profile-store -p yaai-tv` passed 22 store and 61 TV tests. Includes legacy defaults, palette and index round trips, malformed data, duplicate names, renamed profiles and restart isolation.
- `cargo clippy -q -p yaai-tv -p yaai-profile-store --all-targets -- -D warnings`, `cargo fmt --all -- --check`, scoped `git diff --check` and `bin/doc-links check` passed. Evidence in this log.
- Code and data review found no open issues against BP-STORE-004/015/019/020/023, BP-DATA-001/006, BP-RUST-002/031/059 and BP-TEST-007. Android-only JNI compilation and device testing belong to T-070. Ready for validation.

### Validation 2026-12-12 · Codex · attempt 1 · PASS

Independent validation at 2666c67 plus storage diff verified legacy defaults, all palette entries and active ID isolation. cargo test -q -p yaai-profile-store -p yaai-i18n -p yaai-tv, bin/doc-links check and git diff --check 2666c67 passed. Accepted. Cleanup combined with T-070.
