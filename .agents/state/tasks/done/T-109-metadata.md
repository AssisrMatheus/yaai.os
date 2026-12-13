# T-109: Channel and upload age on YouTube cards, views only on playback overlay

- Goal: G3
- Agent: Codex T-109
- Oracle: Android unit tests and Shield inspection of Channel and upload age on YouTube cards, views only on playback overlay
- Attempts: 1/3
- Depends on: none
- Children: none

## Objective

Channel and upload age on YouTube cards, views only on playback overlay

## Done when

- [x] Channel and upload age on YouTube cards, views only on playback overlay
- [x] Applicable regression checks and docs are current

## Notes / evidence

- Write scope and exclusions: TV YouTube card and playback labels, signed read-only metadata and tests. No history edits or navigation changes.
- Governing references: docs/screens/youtube-home.screen.md, tv-home.screen.md, youtube-playback-controls.screen.md and docs/specs/youtube-source.spec.md.
- Evidence and artifact locations: work/t109-rust.log, work/t109-clippy.log.

## Questions

Append dated questions, options, recommendations and answers.

## Attempt log

2026-12-13 · Codex GPT-6.3 Astra implementation 1. Separate card and playback labels, preserve provider wording. Scope TV card presentation and YouTube tile fields only. Check cargo test --locked -p yaai-youtube-source and Android unit tests, then inspect Shield via orchestrator.

MediaServiceCore’s History fixture omitted the age on all 15 recordings. Matched signed TV next metadata supplies relative dateText. The worker reads missing credits serially for visible cards, avoiding player and tracking endpoints. Views appear only in playback metadata. A failed lookup leaves known labels in place.

Scoped cargo test --locked -p yaai-youtube-source -p yaai-tv passed 250 tests with one ignored. Cargo fmt --check and Clippy --all-targets -- -D warnings on both packages passed after adding the missing Debug implementation. bin/doc-links check and git diff --check passed. Self-review covered BP-RUST-092, BP-A11Y-004, BP-A11Y-025, BP-TOKEN-003 and BP-UI-016. Android tests, rendered contrast, large text, remote focus and Shield confirmation remain with the orchestrator.

2026-12-13 independent review (Codex, base 9e6e9e4) passed Shield observations. Fresh final-rust.log and seven.log under work/releases supersede stale runs. 282 Rust tests passed, one ignored. Scoped Clippy, testDebugUnitTest, assembleRelease and assembleHousehold passed. Elgato frames in /tmp/yaai111-*.png show the test recording in Videos with channel and age, playback with 34K views, History before removal, Cancel focused and the refreshed list after a single confirmed removal. Final cards use type weight and whitespace. Device pointer checks remain unverified.

2026-12-13 fresh independent review of 9e6e9e4..1c98c4d, final Android results and /tmp/yaai111-finalcards.png passed. Final labels use whitespace and a heavier channel weight. The combined cleanup is recorded under T-111.
