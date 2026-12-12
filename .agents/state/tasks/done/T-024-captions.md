# T-024: YouTube caption tracks

- Goal: G3
- Agent: Codex captions
- Oracle: cargo test --offline -p yaai-youtube-source and scoped Clippy
- Attempts: 2/3
- Depends on: none
- Children: none

## Objective

Expose Rust public caption track discovery and bounded authenticated-free WebVTT fetch for a selected recording by video ID and selected track. Keep signed URLs private. Support human and auto tracks. Use existing player_response. Parent integrates Android.

## Done when

- [x] Validated caption origin, path, matching video, language and format, safe failures, no credential or URL leaks
- [x] Offline fixtures, docs, checks

## Notes / evidence

May write packages/youtube-source/src/streams/public.rs and streams/public/ plus docs/specs/tv-streams.spec.md and this log only. No live services or devices.

## Questions

## Attempt log

### 2026-12-12 attempt 1, Codex GPT-6.3 Astra implementation, ready for validation

- Parent also authorized pub use in packages/youtube-source/src/streams.rs. Added that export, streams/public.rs and streams/public/captions.rs plus docs/specs/tv-streams.spec.md#recording-captions. Reference inspected locally at MediaServiceCore CaptionTrack.java.
- Discover the matched recording's caption_tracks(video) on demand. Keep CaptionTrack addresses private on the Rust worker and use webvtt(video) after selection. Retrieve anonymous text only through the bounded public player transport.
- cargo test --offline -p yaai-youtube-source exited 0 with 49 passed including 4 caption cases. cargo clippy --offline -p yaai-youtube-source --all-targets -- -D warnings, cargo fmt -p yaai-youtube-source -- --check, RUSTDOCFLAGS="-D warnings" cargo doc --offline -p yaai-youtube-source --no-deps --document-private-items, bin/doc-links check packages/youtube-source docs/specs/tv-streams.spec.md, pnpm exec oxfmt --check docs/specs/tv-streams.spec.md and scoped git diff --check each exited 0.
- yaai-code-review changes mode. BP-RUST-002 fixed by VideoId and TrackId. BP-RUST-062 duplicate BOM regression failed then passed using strip_prefix. BP-SEC-019 guarded against a URL echoed in the label. Reviewed Rust, errors, ownership, data boundaries, security, module design, testing and code organization. Zero open findings.
- No live requests or device work. Parent to validate independently, integrate Android and inspect US and UK examples for actual track availability and rendering. Header validation leaves timing and cue parsing to native decoder.

### Validation 2026-12-12, Claude Opus 5.5, attempt 1, FAIL

49 tests pass. Automatic row allowed missing kind in address, risking manual text under automatic label. Also reject mixed-case keys.

### Attempt 2, parent

Require exact presence of kind=asr for automatic tracks and canonical lowercase query keys. Added missing kind, V and Lang negatives.

### Validation 2026-12-12, Claude Opus 5.5, attempt 2, PASS

3a057d8. 49 tests passed, Clippy, fmt, doc-links and oxfmt clean. Both kind directions and lowercase query keys independently checked. Added missing spec clause. Live tracks and rendering belong to T-003. Debug outputs 20,917,348 KiB below trigger.

### Closure

Adapter accepted at 3a057d8.
