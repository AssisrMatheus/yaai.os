# T-037: YouTube seek thumbnails

- Goal: G3
- Agent: Antigravity Neon
- Oracle: cargo test --offline -p yaai-youtube-source, scoped Clippy -D warnings, fmt, bin/doc-links check
- Attempts: 0/3
- Depends on: T-036
- Children: none

## Objective

Provide real preview sprites from the same public VISIONOS response already fetched for playback, no extra player request. Consult MediaServiceCore and SmartTube. Export streams::recording_with_previews(id: &str) -> Result<(Resolved, Vec<CaptionTrack>, Vec<(u32,Resolved)>, Option<Storyboard>), ResolveError> retaining existing APIs. Public Storyboard::frame(&self, position_ms: u64) -> Option<(u32,u32,u32,u32)> returns sheet number, zero-based cell number within sheet, columns, rows. Storyboard::sheet(&self, number:u32) -> Result<Vec<u8>, ResolveError> bounded JPEG bytes using anonymous approved HTTPS, no redirects, no logging or Debug leaks. Parent handles worker, cache, JNI and cropping.

## Done when

- [ ] Video-bound HTTPS i.ytimg.com approved storyboard paths, safe signature interpolation, validated dimensions, time and grid arithmetic. Missing or malformed and live must not break playback.
- [ ] Pin with offline tests including failure cases. Document, review, run oracle.

May write packages/youtube-source/src/streams.rs, streams/public.rs, streams/public/storyboard.rs, docs/specs/tv-streams.spec.md and this log only. No other edits, commits, network, browser, credentials, devices or cleanup.
