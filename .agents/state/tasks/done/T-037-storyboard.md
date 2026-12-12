# T-037: YouTube seek thumbnails

- Goal: G3
- Agent: Antigravity Neon
- Oracle: cargo test --offline -p yaai-youtube-source, scoped Clippy -D warnings, fmt, bin/doc-links check
- Attempts: 2/3
- Depends on: T-036
- Children: none

## Objective

Provide real preview sprites from the same public VISIONOS response already fetched for playback, no extra player request. Consult MediaServiceCore and SmartTube. Export streams::recording_with_previews(id: &str) -> Result<(Resolved, Vec<CaptionTrack>, Vec<(u32,Resolved)>, Option<Storyboard>), ResolveError> retaining existing APIs. Public Storyboard::frame(&self, position_ms: u64) -> Option<(u32,u32,u32,u32)> returns sheet number, zero-based cell number within sheet, columns, rows. Storyboard::sheet(&self, number:u32) -> Result<Vec<u8>, ResolveError> bounded JPEG bytes using anonymous approved HTTPS, no redirects, no logging or Debug leaks. Parent handles worker, cache, JNI and cropping.

## Done when

- [x] Video-bound HTTPS i.ytimg.com approved storyboard paths, safe signature interpolation, validated dimensions, time and grid arithmetic. Missing or malformed and live must not break playback.
- [x] Pin with offline tests including failure cases. Document, review, run oracle.

May write packages/youtube-source/src/streams.rs, streams/public.rs, streams/public/storyboard.rs, docs/specs/tv-streams.spec.md and this log only. No other edits, commits, network, browser, credentials, devices or cleanup.

## Attempt log

### 2026-12-12 — Attempt 1 (READY FOR VALIDATION)

- Role: Implementation sub-agent
- Provider/model: Antigravity / Gemini 4 Neon (High)
- Approach: Consulted `vendor/MediaServiceCore` (`YouTubeStoryParser.java`, real `playerStoryboardSpecRenderer.spec` fixtures) and `vendor/SmartTube` (`StoryboardManager.java`, `GlideThumbnailTransformation.java`). Documented `### Recording seek previews` and the `playerStoryboardSpecRenderer.spec` accepted coupling in `docs/specs/tv-streams.spec.md`. Added `packages/youtube-source/src/streams/public/storyboard.rs` implementing `Storyboard` (redacted `Debug`, checked `frame(&self, position_ms: u64) -> Option<(u32, u32, u32, u32)>`, anonymous verified no-redirect 5s/2 MiB JPEG `sheet(&self, number: u32) -> Result<Vec<u8>, ResolveError>`) and `discover(player, video)` enforcing exact HTTPS `i.ytimg.com` `/sb/<video_id>/storyboard<digits>_L$L/$N.jpg` paths, isolated path-only `$L`/`$N`/`$M` interpolation, validated `sigh` query tokens, checked dimensions/grid/time arithmetic with `lengthSeconds` fallback for `interval == 0` single-sheet `default` tiers, and highest-resolution timed tier ranking preserving original `$L` indices and first-tier ties. Wired `streams::recording_with_previews` and `streams::Storyboard` in `packages/youtube-source/src/streams/public.rs` and `packages/youtube-source/src/streams.rs` reusing one `player_response(id)` call while retaining all existing APIs and ensuring missing/malformed specs and live broadcasts degrade to `None` without breaking playback.
- Changed paths: `docs/specs/tv-streams.spec.md`, `packages/youtube-source/src/streams.rs`, `packages/youtube-source/src/streams/public.rs`, `packages/youtube-source/src/streams/public/storyboard.rs`, `.agents/state/tasks/open/T-037-storyboard.md`
- Exact oracle & checks:
  - `cargo test --offline -p yaai-youtube-source` -> PASS (`95 passed (2 suites, 0.03s)`)
  - `cargo clippy --offline -p yaai-youtube-source --all-targets -- -D warnings` -> PASS (`No issues found`)
  - `cargo fmt --all -- --check` -> PASS (exit 0)
  - `RUSTDOCFLAGS="-D warnings" cargo doc --offline -p yaai-youtube-source --no-deps --document-private-items` -> PASS (exit 0)
  - `bin/doc-links check` -> PASS (`check ok findings=0 rows=0 shown=0`)
- Self-review (`yaai-code-review`, mode `changes`): Checked `rust.rules`, `rust-errors.rules`, `rust-ownership.rules`, `module-design.rules`, `data-boundaries.rules`, `security.rules`, `logging.rules`, `testing.rules`, `docs/specs/tv-streams.spec.md`, and invariants (`INV-DOCS-001`, `INV-DOCS-007`, `INV-DOCS-009`, `INV-PLAYBACK-001`, `INV-PRODUCT-001`). 3 findings fixed (`BP-DATA-002`: check `playabilityStatus.status == "OK"` inside `discover`; `BP-RUST-062`/`BP-SEC-017`: tighten query value bytes, assert `parsed.as_str() == raw` in `approved_sheet_url`, require `>= 4` bytes for JPEG SOI+marker; `BP-TEST-007`: add exact-tie, oversized spec, and exported `streams::` signature-pinning tests), 1 justified (`BP-RUST-039`: `#[expect(clippy::type_complexity, reason = "...")]` on `recording_with_previews` matching the fixed public tuple contract). Result: 0 open findings.
- Evidence path: inline offline tests in `packages/youtube-source/src/streams/public/storyboard.rs`, `packages/youtube-source/src/streams/public.rs`, and `packages/youtube-source/src/streams.rs`
- Lesson: Keeping `$L`/`$N`/`$M` interpolation strictly on validated path components and appending `sigh=<sig>` only to the query string prevents both injection and accidental `$M`/`$L`/`$N` corruption inside `rs$` signatures.
- Next action: Independent validation by orchestrator/validator.

### Validation 2026-12-12, Codex Astra, attempt 1, FAIL

95 tests, scoped Clippy, fmt and links passed. Empty version accepted by vacuous digit check. Attempt 2 rejects empty versions with a regression in the injection test. Live NASA uses version 3.

### Validation 2026-12-12, Codex Astra, attempt 2, PASS

8bf7459. Scoped tests 95/95, Clippy, format and links passed. Empty version, ID binding, checked cell arithmetic, redaction and bounded JPEG verified. Shield NASA showed changed thumbnails at 15:03 and 15:13 and the seek confirmed at 15:13.
