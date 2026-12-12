# T-019: Jellyfin synchronized lyrics

- Goal: G3
- Agent: Antigravity Jellyfin lyrics
- Oracle: cargo test -p yaai-jellyfin-source and all-targets Clippy pass
- Attempts: 2/3
- Depends on: none
- Children: none

## Objective

Read timed lyric data from authorized Jellyfin using the upstream model. Parent owns the player and TV worker.

## Done when

- [x] Offline tests of time conversion, cue boundaries, empty and malformed responses, authorization, origin and size limits.
- [x] Applicable regression checks and docs are current

## Notes / evidence

- Write scope and exclusions: packages/jellyfin-source/src/{lib,lyrics}.rs, docs/specs/jellyfin-source.spec.md and this log only.
- Governing references: `docs/specs/jellyfin-source.spec.md#synchronized-lyrics`, `docs/specs/player.spec.md#timed-lyrics`, `vendor/jellyfin/Jellyfin.Api/Controllers/LyricsController.cs`, `vendor/jellyfin/MediaBrowser.Model/Lyrics/{LyricDto,LyricLine,LyricLineCue,LyricMetadata}.cs`, `vendor/jellyfin/MediaBrowser.Providers/Lyric/{LrcLyricParser,TxtLyricParser}.cs`.
- Evidence and artifact locations: inline test suite in `packages/jellyfin-source/src/lyrics.rs` (8 offline tests; 28 crate tests total).

## Questions

Append dated questions, options, recommendations and answers.

## Attempt log

Append attempts, validations, escalations and closure per docs/agents.md.

### 2026-12-12 — Attempt 1 (implementation sub-agent, Antigravity / Gemini 4 Neon)

- Approach: Specified `Synchronized lyrics` and accepted couplings in `docs/specs/jellyfin-source.spec.md` from `vendor/jellyfin` (`LyricsController.cs`, `LyricDto`, `LyricLine`, `LyricLineCue`, `LyricMetadata`, `LrcLyricParser`, `TxtLyricParser`), then implemented `pub mod lyrics` (`Line`, `Word`, `Jellyfin::lyrics(&self, item: &ItemId) -> Result<Vec<Line>, Error>`) with `GET Audio/{id}/Lyrics` via the configured origin and sensitive authorization header, 100 ns tick + `Metadata.Offset` conversion to absolute media-clock `Duration`, exact UTF-16 to UTF-8 byte-range translation, per-line cue fallback, line/cue/body bounds, and lyric-free diagnostics (`Line` custom `Debug` + crate `Error`).
- Changed paths: `docs/specs/jellyfin-source.spec.md`, `packages/jellyfin-source/src/lib.rs`, `packages/jellyfin-source/src/lyrics.rs`, `.agents/state/tasks/open/T-019-lyrics.md`.
- Exact oracle & checks:
  - `cargo fmt -p yaai-jellyfin-source -- --check` -> exit 0
  - `cargo test -p yaai-jellyfin-source --offline` -> exit 0 (`28 passed (2 suites, 0.17s)`)
  - `cargo clippy -p yaai-jellyfin-source --all-targets --offline -- -D warnings` -> exit 0 (`No issues found`)
  - `RUSTDOCFLAGS="-D warnings" cargo doc -p yaai-jellyfin-source --no-deps --document-private-items --offline` -> exit 0
  - `bin/doc-links check` -> exit 0 (`check ok findings=0`)
  - `bin/doc-links refs packages/jellyfin-source/src/lyrics.rs` -> exit 0 (`refs ok findings=0 rows=23`)
- Self-review (`yaai-code-review`): 1 blocking finding caught and fixed (sorting lines by unclipped shifted ticks before clamping to `Duration::ZERO` so unsorted pre-zero lines preserve chronological order for tie-breaking), re-verified with all checks green; 0 open findings.
- Evidence path: `packages/jellyfin-source/src/lyrics.rs` (`mod tests`).
- Lesson: Sort shifted timestamps before clamping pre-zero values to `Duration::ZERO`, and pop superseded open-ended pre-zero cues before skipping cues whose shifted end is `<= 0`.
- Next action: READY FOR VALIDATION (`yaai-validate` in fresh session).

### Validation 2026-12-12, Astra, attempt 1, FAIL

28 tests and Clippy passed. BP-TEST-007 cue limit fixture had invalid repeated ranges and started before the line, so could pass without the limit.

### Attempt 2, 2026-12-12, Astra

Replace with valid consecutive millisecond cues and matching ASCII text exactly at and above 4096. Verify line and word counts independently. 29 tests and all-targets Clippy passed.

### Validation 2026-12-12, Astra, attempt 2, PASS

dca1b78. Rechecked valid consecutive millisecond cues at both boundaries and verified preservation of the line. All 29 tests, format and all-targets Clippy passed independently. No gaps. Private target/debug 19,321,160 KiB below trigger, kept warm.
