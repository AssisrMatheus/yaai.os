# T-022: plex-queue

- Goal: G3
- Agent: plex-queue worker
- Oracle: cargo test --offline -p yaai-tv library::plex and cargo test --offline -p yaai-plex-source and scoped Clippy pass
- Attempts: 1/3
- Depends on: none
- Children: none

## Objective

Add inherent public Plex methods queue_item(&self, index: usize) -> Option<(String,String,bool)> returning opaque title key, display title, music flag only for playable current row; queue_play(&mut self, key: &str) -> Reply resolves a fresh direct Play by key on connected session, exact returned key and playable kind verified, including title/credits, timeline and cover. Do not change cursor or stack; no credentials in diagnostics. No Request or Row changes. Parent owns grant scoping and persistence.

## Done when

- [x] All listed cases verified offline, including stale or invalid inputs
- [x] Applicable regression checks and docs are current

## Notes / evidence

- Write scope and exclusions: apps/tv/src/library/plex.rs, packages/plex-source/src and docs/specs/plex-source.spec.md and assigned log only. No live devices, accounts, services, secrets or other edits.
- Governing references: docs/specs/queue.spec.md, tv-library.spec.md, profile-store.spec.md.
- Evidence and artifact locations:

## Questions

Append dated questions, options, recommendations and answers.

## Attempt log

Append attempts, validations, escalations and closure per docs/agents.md.

### 2026-12-12 attempt 1 (implementation worker, Claude Opus 5.5)

- Approach: adapter `PlexServerClient::play_item(&ItemKey) -> Result<(Item, DirectPlay), PlexError>` parses the same `/library/metadata/{key}` response once (shared private `resolve`; `direct_play` unchanged in behaviour) and returns `Malformed("metadata item")` unless the row has a valid key and nonblank title equal to the requested key. TV: `Plex::queue_item(&self, usize) -> Option<(String, String, bool)>` reads only a playable media row of the current collection; `Plex::queue_play(&mut self, &str) -> Reply` parses `ItemKey`, requires `State::Ready`, rejects nonplayable fresh kinds, builds the stream (title, artist, album, cover, resume, token header) from fresh metadata through a shared `stream` helper also used by `open`, and sets the timeline key only on success. Pages and focus are untouched.
- Changed: `packages/plex-source/src/server.rs`, `packages/plex-source/src/server/tests.rs`, `apps/tv/src/library/plex.rs`, `docs/specs/plex-source.spec.md` (direct playback rule for opening by key).
- Oracle: `cargo test --offline -p yaai-plex-source` 25 passed; `cargo clippy -p yaai-plex-source --all-targets -D warnings` clean in the shared checkout. `cargo test --offline -p yaai-tv library::plex` 7 passed and `cargo clippy -p yaai-tv -p yaai-plex-source --all-targets -D warnings` clean, run in a `git archive HEAD` snapshot (`/tmp/t022.ueZo`) with only these files overlaid, because the shared checkout's uncommitted T-021 `packages/jellyfin-source/src/catalogue.rs:305` fails to compile (E0493) and yaai-tv depends on it. Mutations removing the playable-kind guard or the key-equality guard each fail `queue_reads_current_rows_and_plays_verified_fresh_metadata`. `rustfmt --check` and `bin/doc-links check` pass.
- Cases: non-ready worker, section and nonplayable rows, out-of-range index, invalid keys (empty, traversal, query, 21 digits), mismatched returned key, nonplayable fresh kind, 404, 401, timeline carries the queued key, failures keep the previous timeline key and stack, forget disconnects.
- Lesson: rerun the yaai-tv oracle in the shared checkout once T-021 compiles. Gaps: Android-target Clippy not run; bridge, grant scoping and persistence belong to the parent. Next: validation.

### Validation 2026-12-12 Antigravity Gemini 4 Neon attempt 1 PASS

c9d870b. 25 adapter tests and 7 Plex TV tests, scoped Clippy, fmt, doc links passed. Fresh keys checked without moving cursor, no leakage in errors. Section rejection verified by inspection. Private target/debug 20,460,536 KiB, below cleanup trigger. Closed by orchestrator.
