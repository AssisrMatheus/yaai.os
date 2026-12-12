# T-024: YouTube caption tracks

- Goal: G3
- Agent: Codex captions
- Oracle: cargo test --offline -p yaai-youtube-source and scoped Clippy
- Attempts: 1/3
- Depends on: none
- Children: none

## Objective

Expose Rust public caption track discovery and bounded authenticated-free WebVTT fetch for a selected recording by video ID and selected track. Keep signed URLs private. Support human and auto tracks. Use existing player_response. Parent integrates Android.

## Done when

- [ ] Validated caption origin, path, matching video, language and format, safe failures, no credential or URL leaks
- [ ] Offline fixtures, docs, checks

## Notes / evidence

May write packages/youtube-source/src/streams/public.rs and streams/public/ plus docs/specs/tv-streams.spec.md and this log only. No live services or devices.

## Questions

## Attempt log
