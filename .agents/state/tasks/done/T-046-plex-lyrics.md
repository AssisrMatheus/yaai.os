# T-046: Plex timed lyrics

- Goal: G3
- Agent: Claude Opus 5.5
- Oracle: cargo test --offline -p yaai-plex-source and scoped all-target Clippy
- Attempts: 3/3
- Depends on: T-005
- Children: none

## Objective

Add PlexServerClient::timed_lyrics(&ItemKey) -> Result<Vec<(u64, String)>, PlexError>, returning ordered line offsets in milliseconds and plain lyric text. Use matching active track metadata, typed stream 4 from the chosen part, canonical /library/streams/<digits> on the verified server only. Consult vendor/Rivulet/RivuletCore/Plex/PlexNetworkManager+Music.swift and vendor/Moonfin-Core/packages/server_plex/lib/src/api/plex_items_api.dart first. Never return fabricated timings. Parent owns worker, player and real checks.

## Done when

- [x] Strict path, identity, size and timing validation with deterministic fixtures. No lyrics or credential logging, no existing API changes.
- [x] Spec first, tests and Clippy clean. Only packages/plex-source/src/, docs/specs/plex-source.spec.md and this task attempt log. No network, new dependency, device, private data, git writes or cleanup.

## Attempt log

### 2026-12-12 attempt 1

- Role: implementation sub-agent, Claude Opus 5.5.
- Approach: spec section `#timed-lyrics` first, then `server/lyrics.rs` adding `PlexServerClient::timed_lyrics(&ItemKey) -> Result<Vec<(u64, String)>, PlexError>`. Fresh `/library/metadata/{key}`; row must answer the key with type `track`; part chosen as direct playback does (else `NoDirectPlay`); first `streamType` 4 stream; key must equal `/library/streams/{id}` on the chosen origin (else `Malformed("lyric stream")`, no request). Stream 404, no stream, no `Lyrics` or `timed` not true return empty. Timed lines need `startOffset`, non-decreasing, at most the positive track duration; spans joined, control characters removed, trimmed; over 5,000 lines or 1,000 characters is malformed. Whole response rejected on any violation. No logging, no new error variant or dependency, no existing API changed.
- Changed: `docs/specs/plex-source.spec.md` (description, Timed lyrics section, accepted coupling), `packages/plex-source/src/server.rs` (`mod lyrics;`), `packages/plex-source/src/server/lyrics.rs`, `packages/plex-source/src/server/lyrics/tests.rs` (six inline-fixture tests).
- Oracle: `cargo test --offline -p yaai-plex-source` -> 45 passed, 0 failed (6 lyrics tests). `cargo clippy --offline -p yaai-plex-source --all-targets -- -D warnings` -> no issues. `cargo fmt -p yaai-plex-source -- --check` -> 0. `bin/lint` on changed files -> 0 findings. `bin/doc-links check docs/` -> ok.
- Review: yaai-code-review against rust, rust-errors, module-design, data-boundaries, testing, security rules. Fixed BP-RUST-051 unused `Url` result and BP-RUST-038 format args; simplified duration handling. Justified: `u64` milliseconds (BP-RUST-009) and strict lyric parsing (BP-DATA-005) are fixed by the task API and spec.
- Evidence: command output above; no device, network or private data used.
- Gaps: real Plex servers (LyricFind streams, `timed` flag presence, offsets past duration) unverified; parent owns worker, player and device checks. `docs/specs/tv-library.spec.md` shows unrelated modifications not made by this attempt.
- Next: validation.

### Validation 2026-12-12, Codex, attempt 1, FAIL

f14a43b + c4d4bef. All 45 tests and Clippy passed. Missing id on first type-4 stream fell through to next stream and zero duration on part hid track duration. Path, identity and session checks otherwise passed.

### Attempt 2, Codex

Added both regressions (failed before change, work/g3-r72-red). Select first positive duration and first type-4 entry before strict decoding. Removed unused 404 from script after verifying no subsequent request. 47 pass, Clippy and doc-links clean work/g3-r72. Scope restricted to lyrics.rs, lyrics/tests.rs. Await fresh validation.

### Validation 2026-12-12, Codex, attempt 2, FAIL

4e9d600..97e7b8d. Both prior findings resolved. 47 pass, scoped Clippy and formatting clean. Empty metadata under HTTP 200 must report malformed. Actual NotFound.

### Attempt 3, Codex

Separated HTTP 404 (NotFound) from empty 200 metadata (Malformed) with both cases tested.

### Validation 2026-12-12, Codex, attempt 3, PASS

4e9d600..6d12d40. 47/47 tests including 8 lyrics cases, Clippy and formatting. Verified malformed first streams, 404 vs malformed metadata, first positive bound, origin, timing and logging. No remaining gaps for T-046. Parent Shield check Blood Sport: Plex metadata 200, no lyric request, unavailable state /tmp/g3-diag72lyrics-sm.png. Jellyfin same title with line and progress /tmp/g3-diag72sing-sm.png. No positive live Plex example verified.
