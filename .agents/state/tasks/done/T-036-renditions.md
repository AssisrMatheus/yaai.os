# T-036: Recording quality choices

- Goal: G3
- Agent: Antigravity Neon
- Oracle: cargo test --offline -p yaai-youtube-source, scoped Clippy -D warnings, fmt, bin/doc-links check
- Attempts: 1/3
- Depends on: T-012
- Children: none

## Objective

Return alternative native video qualities from the same public player response in Rust. Add a public streams::recording_choices(id: &str) -> Result<(Resolved, Vec<CaptionTrack>, Vec<(u32, Resolved)>), ResolveError>. The first value is the current default. The third is descending distinct heights including the default's height for recordings only. Each choice must win the existing ranking restricted to its height, retaining eligible audio. Keep the existing APIs. Live choices remain empty. No additional requests or dependency. Prefer one shared ranking pass. No secret-bearing debug.

## Done when

- [x] Prove via offline tests that all normal security and codec rules, best ranking, paired audio and order apply even with unsafe or duplicate rows. No change to live.
- [x] Document the contract and pass oracle and self-review.

## Notes / evidence

May write packages/youtube-source/src/streams.rs, packages/youtube-source/src/streams/public.rs, docs/specs/tv-streams.spec.md and this log. No other edits. No network, browser, device, account, cleanup or commits. Parent owns TV wire and controls.

## Attempt log

### 2026-12-12 — Attempt 1 (READY FOR VALIDATION)

- Role: Implementation sub-agent
- Provider/model: Antigravity / Gemini 4 Neon (High)
- Approach: Documented `### Recording quality choices` in `docs/specs/tv-streams.spec.md`. Refactored `packages/youtube-source/src/streams.rs` around one shared ranking pass (`rank` + `materialize`) returning both the overall default and descending distinct recording height winners (`select_choices`), keeping `select`/`resolve` and live behavior unchanged. Added `streams::recording_choices(id: &str) -> Result<(Resolved, Vec<CaptionTrack>, Vec<(u32, Resolved)>), ResolveError>` in `packages/youtube-source/src/streams/public.rs` reusing one `player_response(id)` call via shared `prepare`/`presentation_choices`/`resolve_public_choices`, with offline tests in both modules covering security/codec/HDR/DRM/cipher/ad/blocked-DASH/lone-video filtering, per-height ranking and first-row ties, non-top default inclusion, paired audio, invalid captions, live empty choices and redacted `Debug` output.
- Changed paths: `docs/specs/tv-streams.spec.md`, `packages/youtube-source/src/streams.rs`, `packages/youtube-source/src/streams/public.rs`, `.agents/state/tasks/open/T-036-renditions.md`
- Exact oracle & checks:
  - `cargo test --offline -p yaai-youtube-source` -> PASS (`86 passed (2 suites, 0.06s)`)
  - `cargo clippy --offline -p yaai-youtube-source --all-targets -- -D warnings` -> PASS (`No issues found`)
  - `cargo fmt --all -- --check` -> PASS (exit 0)
  - `RUSTDOCFLAGS="-D warnings" cargo doc --offline -p yaai-youtube-source --no-deps --document-private-items` -> PASS (exit 0)
  - `bin/doc-links check` -> PASS (`check ok findings=0 rows=0 shown=0`)
- Self-review (`yaai-code-review`, mode `changes`): Checked `rust.rules`, `rust-errors.rules`, `rust-ownership.rules`, `module-design.rules`, `data-boundaries.rules`, `security.rules`, `testing.rules`, `docs/specs/tv-streams.spec.md`, and invariants (`INV-DOCS-001`, `INV-DOCS-007`, `INV-DOCS-009`, `INV-PLAYBACK-001`, `INV-PRODUCT-001`). 1 finding fixed (`BP-MOD-003` / `BP-RUST-028`: expanded `recording_choices` rustdoc to state ordering and live semantics, plus lone-video test coverage), 1 justified (`BP-RUST-039`: `#[expect(clippy::type_complexity, reason = "...")]` on `recording_choices` to match the exact T-036 public signature without adding extra public types). Result: 0 open findings.
- Evidence path: inline unit tests in `packages/youtube-source/src/streams.rs` and `packages/youtube-source/src/streams/public.rs`
- Lesson: Keeping `select_choices` private to `streams` and `PublicChoices` private to `public` preserves the exact requested public API while keeping `clippy::type_complexity` confined to the single mandated signature.
- Next action: Independent validation by orchestrator/validator.

### Validation 2026-12-12 Claude Opus 5.5 attempt 1 PASS

5df2677 equivalent working tree, scoped offline tests, Clippy, fmt, links clean. Inspected single shared rank, stable ties and descending order, default not necessarily highest, paired audio, excluded unsafe URLs/DRM/ad, empty live choices and Debug redaction. No blocking gaps. Parent ARMv7 verification in T-003. Shared target/debug 9558052 KiB retained.
