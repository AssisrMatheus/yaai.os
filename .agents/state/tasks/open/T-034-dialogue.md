# T-034: Portable ASS typography and inline emphasis

- Goal: G3
- Agent: Antigravity Neon
- Oracle: cargo test --offline -p yaai-player and scoped Clippy with -D warnings
- Attempts: 0/3
- Depends on: none
- Children: none

## Objective

Implement bounded Rust ASS/SSA dialogue styling in packages/player/src/ass.rs. Native Media3 stays responsible for sample timing and layout. Parse header style definitions (including font) and inline overrides. Public API ass::styled(header: &str, sample: &str) -> Vec<Line>, where header can be empty, sample is a full file or one or more Dialogue: lines including a Format: line (Matroska uses Start, End, ReadOrder, Layer, Style, Name, MarginL, MarginR, MarginV, Effect, Text). Each Line { pub text: String, pub runs: Vec<Run> } with Run { pub start: usize, pub end: usize, pub font: Option<String>, pub color: Option<u32>, pub bold: Option<bool>, pub italic: Option<bool>, pub underline: Option<bool>, pub strike: Option<bool>, pub size: Option<u16>, pub karaoke_ms: Option<(u32,u32)> }. Range UTF16 half open for Android and Swift. Color straight ARGB. Size ASS units. Karaoke start/end relative to line. No bitmap or drawings, ignore unsupported tags safely. No new dependencies.

## Done when

- [ ] Deterministic tests cover mixed styled text, unicode, colors, reset, named styles, stripped tags, line breaks, karaoke, malformed and hostile limits.
- [ ] Source spec and checks, self review complete.

## Notes / evidence

May write packages/player/src/{ass,lib}.rs, docs/specs/player.spec.md and this task log only. No overlap, credentials, network, browser, device, cleanup or commits. Parent owns Android bridge. Use AGENTS.md, yaai-workflow, docs first. INV-PLAYBACK-001.
