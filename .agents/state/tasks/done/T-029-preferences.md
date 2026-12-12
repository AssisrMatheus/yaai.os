# T-029: Profile presentation and playback preferences

- Goal: G3
- Agent: Claude
- Oracle: cargo test --offline -p yaai-profile-store and scoped Clippy
- Attempts: 1/3
- Depends on: none
- Children: none

## Objective

Expose ProfileStore::preferences(id: ProfileId) -> Result<Preferences, StoreError> and save_preferences(id, &Preferences) for TV profile settings. Public Preferences derives Serialize, Deserialize, Clone, PartialEq, Debug and Default. Use these exact field names and types and defaults. scale: u16 (90/100/110 default 100), columns: u8 (4/5/6 default 5), sponsorblock, dearrow, reduced_motion, captions: bool (false), speed: u16 (75/100/125/150/175 default 100), and categories: Vec<Category> with public key: String, label: Option<String>, visible: bool. Each key once, default all visible in order resume, youtube, subscriptions, later, recent, music. Custom trimmed label 1..32 characters, no controls, None uses app default. At least one visible.

## Done when

- [x] Validated atomic per-profile save, default on old rows, no silent reset on corruption, bounded serde parsing, isolation/restart tests, docs and review.
- [x] Offline oracle clean.

## Notes / evidence

May write packages/profile-store/src/{lib,preferences}.rs, packages/profile-store/migrations/20261212000003_preferences/, docs/specs/profile-store.spec.md and this log. No other edits, network, device, auth, browsers or commits.

## Attempt log

### 2026-12-12 attempt 1 · implementation sub-agent · Claude Opus 5.5

Documented `#preferences` in docs/specs/profile-store.spec.md first, then added migration `20261212000003_preferences` (nullable `profile.preferences_json`, SQLite CHECK for JSON object of at most 4096 bytes) and `packages/profile-store/src/preferences.rs` with public `Preferences`, `Category` and option constants (`SCALES`, `COLUMNS`, `SPEEDS`, `CATEGORY_KEYS`, `LABEL_LIMIT`). `ProfileStore::preferences` reads null as defaults and checks length before a `deny_unknown_fields` parse plus full revalidation, returning `InvalidData` without resetting. `save_preferences` trims labels, validates the whole value (`StoreError::InvalidPreferences`) and writes one UPDATE. Categories must be a permutation of the six keys with at least one visible. Updated the queue-label migration test to revert both newer migrations. Types are imported from `yaai_profile_store::preferences` (no root re-export).

Tests: defaults and per-profile restart round trip, old-row migration reads defaults, every rejected value plus 32/33 label boundary, missing profiles, aborted write keeps prior value, corrupt rows (unknown field, out-of-range, u8 overflow, duplicate key, untrimmed label, none visible) fail closed and stay stored, SQLite rejects non-object, malformed and oversize text, explicit save repairs.

Code review (changes mode) pages: rust, rust-errors, module-design, data-store, testing, code-organization. One finding fixed: root `pub use` re-export gave two paths (code-organization "import from the defining module"). Justified: BP-STORE-007/010, the spec stores one validated JSON value per profile like the queue and label sidecars; SQLite enforces shape and bound, Rust enforces value rules on save and read. BP-RUST-063, own store data fails closed per task "no silent reset". `struct_excessive_bools` expected with reason: four independent toggles mandated by the task, not exclusive states (BP-RUST-003). 0 open.

Commands exited 0: `cargo fmt -p yaai-profile-store -- --check`, `cargo test --offline -p yaai-profile-store` (18 passed), `cargo clippy --offline -p yaai-profile-store --all-targets -- -D warnings`, `bin/doc-links check` (0 findings), oxfmt check on the spec, scoped `git diff --check`. No UI/JNI, network, device or commits. Ready for independent validation.

### Validation 2026-12-12 OpenAI Codex attempt 1 PASS

6f61e42. Independent yaai-validate and yaai-data-review, 18 tests, scoped Clippy, fmt and diff checks passed. Verified old rows, isolation, constraints, typed key filter, atomic save and corrupt-data rejection. No open findings. Shared target/debug 8,380,712 KiB.
