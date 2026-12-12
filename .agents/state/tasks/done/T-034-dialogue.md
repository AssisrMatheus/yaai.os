# T-034: Portable ASS typography and inline emphasis

- Goal: G3
- Agent: Antigravity Neon
- Oracle: cargo test --offline -p yaai-player and scoped Clippy with -D warnings
- Attempts: 2/3
- Depends on: none
- Children: none

## Objective

Implement bounded Rust ASS/SSA dialogue styling in packages/player/src/ass.rs. Native Media3 stays responsible for sample timing and layout. Parse header style definitions (including font) and inline overrides. Public API ass::styled(header: &str, sample: &str) -> Vec<Line>, where header can be empty, sample is a full file or one or more Dialogue: lines including a Format: line (Matroska uses Start, End, ReadOrder, Layer, Style, Name, MarginL, MarginR, MarginV, Effect, Text). Each Line { pub text: String, pub runs: Vec<Run> } with Run { pub start: usize, pub end: usize, pub font: Option<String>, pub color: Option<u32>, pub bold: Option<bool>, pub italic: Option<bool>, pub underline: Option<bool>, pub strike: Option<bool>, pub size: Option<u16>, pub karaoke_ms: Option<(u32,u32)> }. Range UTF16 half open for Android and Swift. Color straight ARGB. Size ASS units. Karaoke start/end relative to line. No bitmap or drawings, ignore unsupported tags safely. No new dependencies.

## Done when

- [x] Deterministic tests cover mixed styled text, unicode, colors, reset, named styles, stripped tags, line breaks, karaoke, malformed and hostile limits.
- [x] Source spec and checks, self review complete.

## Notes / evidence

May write packages/player/src/{ass,lib}.rs, docs/specs/player.spec.md and this task log only. No overlap, credentials, network, browser, device, cleanup or commits. Parent owns Android bridge. Use AGENTS.md, yaai-workflow, docs first. INV-PLAYBACK-001.

### Attempt 1 (2026-12-12)

- Role: implementer (`antigravity`, Gemini 4 Neon)
- Approach: Documented `### Styled dialogue` in `docs/specs/player.spec.md` first (`INV-DOCS-001`, `INV-PLAYBACK-001`), then implemented `packages/player/src/ass.rs` and exported `pub mod ass` in `packages/player/src/lib.rs` with zero new dependencies. Supports `[V4+ Styles]` / `[V4 Styles]` header definitions, dynamic `Format:` layouts (standard ASS and 11-column Matroska), inline overrides (`\fn`, `\fs`, `\c`, `\1c`, `\alpha`, `\1a`, `\b`, `\i`, `\u`, `\s`, `\r`, `\r<style>`, karaoke `\k`/`\K`/`\kf`/`\ko`/`\kt`), UTF-16 half-open coalesced runs, `\N`/`\n` (`WrapStyle: 2` aware)/`\h`, drawing suppression (`\p1`+), parenthesised `\t(...)` skipping, and bounded budgets (1 MiB header/sample, 512 styles, 4,096 lines, 16 KiB/line, 256 runs/line, 512 tags/line, 128-byte names).
- Changed: `docs/specs/player.spec.md`, `packages/player/src/lib.rs`, `packages/player/src/ass.rs`, `.agents/state/tasks/open/T-034-dialogue.md`
- Checks:
  - `cargo test --offline -p yaai-player` -> PASS (26 passed: 25 unit/integration + 1 doctest, 0.02s)
  - `cargo clippy --offline -p yaai-player --all-targets -- -D warnings` -> PASS (No issues found)
  - `RUSTDOCFLAGS="-D warnings" cargo doc --offline -p yaai-player --no-deps --document-private-items` -> PASS (0 warnings)
  - `cargo fmt -p yaai-player -- --check` -> PASS
  - `bin/doc-links check` -> PASS (`findings=0`)
  - `bin/doc-links refs packages/player/src/ass.rs` -> PASS (`findings=0`, 22 edges)
- Self-review (`yaai-code-review`): 2 findings fixed (named hex-digit constants `BP-RUST-008`, richer contract doc + doctest `BP-MOD-003`/`BP-RUST-030` + exact boundary tests `BP-TEST-007`), 0 open.
- Lesson: Resetting `Section::None` between `header` and `sample` prevents a header ending in `[V4+ Styles]` from capturing a bare Matroska `Format:` line in `sample`; parenthesis-aware tag splitting keeps `\t(...)` inner tags from leaking.
- Next action: READY FOR VALIDATION (`yaai-validate`) and Android bridge integration by parent.

### Validation 2026-12-12 OpenAI Codex attempt 1 FAIL

26 tests, scoped Clippy, fmt, rustdoc passed. A drawing start beyond the 512th override could leak path coordinates as dialogue. Required drawing suppression after typography budget.

### Attempt 2

Parent continued scanning drawing mode and reset controls after budget. Added a 513th-tag regression preserving adjacent speech. Added line base size for leading size overrides. Tests with UTF-16, timing, reset and bounds passed.

### Validation 2026-12-12 Claude Opus 5.5 attempt 2 PASS

84add22 equivalent diff on 69621ef, 27 player tests, Clippy, fmt clean. Tag 513 drawing suppression and UTF-16, overrides, color, timing and reset passed. Parent moved misplaced test comment. Mapping extension in T-003. Shared debug 9284316 KiB retained.
