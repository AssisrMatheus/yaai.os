# T-047: Recording audio choices

- Goal: G3
- Agent: Antigravity Neon
- Oracle: cargo test --offline -p yaai-youtube-source, scoped Clippy -D warnings, fmt, bin/doc-links check
- Attempts: 2/3
- Depends on: T-036, T-037
- Children: none

## Objective

Expose safe recording audio alternatives in the portable selector. Keep recording_with_previews unchanged. Add public streams::recording_inventory(id: &str) -> Result<RecordingInventory, ResolveError> from the same single player response. Public fields presentation: Resolved, captions: Vec<CaptionTrack>, choices: Vec<(u32, Resolved)>, storyboard: Option<Storyboard>, audio: Vec<RecordingAudio>. RecordingAudio public fields name: String, url: String. Only expose choices when multiple distinct validated audioTrack ids are available for direct recordings, first must match default presentation audio. Keep best eligible audio per track (including dubbed alternatives), use short safe provider displayName or language fallback, skip ambiguous/unsupported. No new requests or dependency. No secret-bearing Debug.

## Done when

- [x] Prove via offline tests same eligibility, default correspondence, malformed handling, order and duplicates, no change to live or unsafe formats.
- [x] Document contract and pass oracle and self-review.

## Notes / evidence

May write packages/youtube-source/src/streams.rs, packages/youtube-source/src/streams/public.rs, packages/youtube-source/src/streams/public/audio.rs, docs/specs/tv-streams.spec.md and this task. No network, browser, device, account, cleanup or commits. Parent owns TV wire and UI.

## Questions

None.

## Attempt log

### 2026-12-12 — Attempt 1 (Implementer, Antigravity / Gemini 4 Neon)

- **Approach**: Updated `docs/specs/tv-streams.spec.md` first with `### Recording audio choices` and `audioTrack` accepted coupling (referencing `vendor/MediaServiceCore`). Implemented `packages/youtube-source/src/streams/public/audio.rs` reusing `normalize`, `streams::endpoint`, `streams::audio` and `NativeLocator::new` so eligibility and ranking match default audio selection exactly; validated `audioTrack.id` (`<lang>` or `<lang>.<digits>`) and `displayName` (trimmed, <=128 bytes, no controls or `://`, language fallback), withheld ambiguous duplicate winning URLs and >256 tracks, and required >=2 distinct tracks with unique default match placed first in provider order. Added `RecordingInventory` and `recording_inventory` in `public.rs` and re-exported from `streams.rs`, keeping `recording_with_previews` unchanged and redacting `Debug`.
- **Changed**: `docs/specs/tv-streams.spec.md`, `packages/youtube-source/src/streams.rs`, `packages/youtube-source/src/streams/public.rs`, `packages/youtube-source/src/streams/public/audio.rs`, `.agents/state/tasks/open/T-047-audio.md`.
- **Oracle**: `cargo fmt --all -- --check && cargo clippy --offline -p yaai-youtube-source --all-targets -- -D warnings && cargo test --offline -p yaai-youtube-source && RUSTDOCFLAGS="-D warnings" cargo doc --offline -p yaai-youtube-source --no-deps --document-private-items && bin/doc-links check`
- **Observed**: All PASS (exit 0); `cargo clippy` 0 issues, `cargo test` 108 passed (2 suites, 0.15s), `cargo doc` 0 warnings, `bin/doc-links check` 0 findings. Self-review against `rust.rules`, `rust-errors.rules`, `module-design.rules`, `security.rules`, `testing.rules`: 0 open findings.
- **Evidence**: Offline unit tests in `audio.rs`, `public.rs`, and `streams.rs`.
- **Lesson**: Sharing `normalize`, `endpoint` and `audio` directly with `public/audio.rs` prevents eligibility or ranking drift from default stream selection; checking `normalized.get("vcodec")` avoids `clippy::indexing_slicing` on owned `Value`.
- **Next action**: Ready for independent validation (`yaai-validate`) and parent TV wiring.

### Validation 2026-12-12, Codex Astra attempt 1, FAIL

91b93b0. 108 tests, Clippy, formatting, docs and links clean. Duplicate URL ambiguity missed a losing candidate sharing a winner’s URL. Parent wiring cdf0757 passes static review.

### Attempt 2, Codex Astra

Collect ownership for every eligible endpoint before choosing winners. Test conflicting lower-ranked rows for both a default and an alternate track. Keep signed URLs inside the worker.

### Validation 2026-12-12, Codex Astra, attempt 2, PASS

91b93b0 and ed89805. Both lower-ranked URL collisions reproduced before fix. Independent 109 tests, Clippy, fmt, rustdoc and links pass. Parent cdf0757 static review passed. Device evidence in T-003.
