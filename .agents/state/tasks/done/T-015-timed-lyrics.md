# T-015: timed-lyrics

- Goal: G3
- Agent: Codex Astra medium
- Oracle: cargo test -p yaai-player and cargo clippy -p yaai-player --all-targets -- -D warnings
- Attempts: 1/3
- Depends on: none
- Children: none

## Objective

Parse synchronized LRC including enhanced word timing and offsets in Rust. Return active line, word and progress on arbitrary seeks. Bound and test malformed, missing and multilingual input.

## Done when

- [x] Parse synchronized LRC including enhanced word timing and offsets in Rust. Return active line, word and progress on arbitrary seeks. Bound and test malformed, missing and multilingual input.
- [x] Applicable regression checks and docs are current

## Notes / evidence

- Write scope and exclusions: packages/player/src/lyrics.rs, module registration in packages/player/src/lib.rs and docs/specs/player.spec.md. No device, server, credentials, browser or commits.
- Governing references: docs/architecture/layers.md and assigned spec.
- Evidence and artifact locations:

## Questions

Append dated questions, options, recommendations and answers.

## Attempt log

Append attempts, validations, escalations and closure per docs/agents.md.

### 2026-12-12 · Attempt 1 · implementation · OpenAI Codex Astra medium

Document the LRC contract, index timestamps and relative word boundaries, then exercise arbitrary seeks through the public interface. Share repeated rows by index to bound expansion.

- Changed this log, `docs/specs/player.spec.md#timed-lyrics`, `packages/player/src/lyrics.rs` and `packages/player/src/lib.rs`. Positive offsets advance the lyric clock. Open intervals have no fraction.
- Evidence in `packages/player/src/lyrics.rs` tests. `cargo test -p yaai-player` exited 0 with 7 unit (5 lyrics) and 6 integration tests. `cargo clippy -p yaai-player --all-targets -- -D warnings` initially rejected assertions inside Result-returning tests and exited 0 after switching to ordinary tests.
- `cargo fmt -p yaai-player -- --check`, `cargo check -p yaai-player --all-targets`, `RUSTDOCFLAGS="-D warnings" cargo doc -p yaai-player --no-deps --document-private-items`, `bin/doc-links check docs/` and `bin/doc-links check` exited 0.
- yaai-code-review changes mode covered rust, rust-errors, rust-ownership, module-design, layers, data-boundaries, performance and testing. BP-DATA-016 / BP-TEST-005 (100) fixed. `cargo test -p yaai-player missing_or_malformed` reproduced a whitespace-only active line between empty enhanced markers. Clearing blank text after removing markers fixed the regression. 1 fixed, 0 open. Checked BP-RUST-059–062, BP-RUST-074–079, BP-MOD-002–006, BP-LAYER-004, BP-PERF-001 and BP-TEST-001–007. Manual Error impl follows the dependency-free player convention (BP-RUST-045). No allocator instrumentation or device measurement.
- Next action is independent validation. Workspace-wide gates and build cleanup remain with orchestration.

### Validation 2026-12-12, Claude Opus 5.5, attempt 1, PASS

4d15295. 13 tests, clippy and formatting passed. Independent seek, ties, Unicode ranges, offsets, overflow and bounds checks. Literal less-than signs can be mistaken for malformed word markers. Malformed starts count toward input budget. Debug build retained at 3526188 KiB.
