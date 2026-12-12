# T-017: jellyfin

- Goal: G3
- Agent: TV library jellyfin
- Oracle: cargo test -p yaai-tv library::jellyfin and cargo clippy -p yaai-tv --all-targets -- -D warnings
- Attempts: 1/3
- Depends on: none
- Children: none

## Objective

Implement jellyfin session for the TV worker using existing adapter and profile store.

## Done when

- [x] Restore, pairing, list, open, search, paging, back, stream plans and grant isolation covered by offline tests and review.
- [x] Applicable regression checks and docs are current

## Notes / evidence

- Write scope and exclusions: apps/tv/src/library/jellyfin.rs and assigned log. No device, real accounts, server, credentials, browser or commits.
- Governing references: docs/specs/tv-library.spec.md and jellyfin-source.spec.md
- Evidence and artifact locations: `apps/tv/src/library/jellyfin.rs` (11 offline unit tests against disposable SQLite `ProfileStore` and deterministic fake Jellyfin backend).

## Questions

Append dated questions, options, recommendations and answers.

## Attempt log

Append attempts, validations, escalations and closure per docs/agents.md.

2026-12-12 Implementation sub-agent (Antigravity / Gemini 4 Neon), attempt 1.

- Approach: Implemented `pub struct Jellyfin` (implementing `super::Session` and leak-free `fmt::Debug`) and typed `pub struct ActiveMedia` handle in `apps/tv/src/library/jellyfin.rs`, backed by a private `Backend`/`ClientApi` seam (`Live` over `yaai_jellyfin_source` + boundary monotonic clock via `BP-RUST-075`, and `FakeBackend` for offline tests) and `yaai_profile_store::ProfileStore`. Models `Disconnected`/`Pairing`/`Unsaved`/`Connected` states exclusively; retains unsaved grants for `RetrySave`; returns full accumulated rows on `More` with focus on first newly appended item; restores page, focus and cursor on `Back`; prepares direct `Stream`s with `Authorization` header and ms resume position while recording `ActiveMedia`; revokes only this profile's Jellyfin grant on `Unauthorized` and retains grants on transient errors.
- Changed paths: `apps/tv/src/library/jellyfin.rs`, `.agents/state/tasks/open/T-017-jellyfin.md`.
- Oracle & checks:
  - `cargo test -p yaai-tv library::jellyfin` -> PASS (11 passed, 0 failed)
  - `cargo clippy -p yaai-tv --all-targets -- -D warnings` -> PASS (No issues found)
  - `cargo fmt --all -- --check` -> PASS
  - `RUSTDOCFLAGS="-D warnings" cargo doc -p yaai-tv --no-deps --document-private-items` -> PASS
  - `bin/doc-links check` -> PASS (findings=0)
- Self-review (`yaai-code-review`, mode: changes): Checked `rust.rules`, `rust-errors.rules`, `rust-ownership.rules`, `module-design.rules`, `data-boundaries.rules`, `security.rules`, `testing.rules`, `tv-library.spec.md`, `jellyfin-source.spec.md`, `profile-store.spec.md`, and `product`/`playback`/`layers` invariants. 0 open findings (fixed pedantic clippy items in tests and `Core::request` pass-by-reference during implementation; one justified `#[expect(clippy::disallowed_methods)]` at `Live::now` per BP-RUST-075).
- Lesson: `yaai_jellyfin_source::catalogue::Cursor` has a private field, so making the cursor an associated type on the internal `Backend`/`ClientApi` seam keeps offline pagination and cursor-isolation tests strict without widening package visibility.
- Next action: READY FOR VALIDATION (independent validator check).

### Validation 2026-12-12, Claude Opus 5.5, attempt 1, PASS

Reviewed f7bae1f plus staged worker and boundary. Eleven offline tests, TV all-target Clippy, format and doc-links passed independently. Verified grants, expiry, retry, cursor and origin handling. Explicit pairing can replace a connected session and explicit cancellation can discard an unsaved grant. The UI reserves these actions for a disconnected account and pending pairing respectively. Device validation stays in T-003.
