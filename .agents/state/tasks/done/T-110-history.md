# T-110: Hold OK to remove one watched video from YouTube history anywhere including Videos History

- Goal: G3
- Agent: Codex T-110
- Oracle: Android unit tests and Shield inspection of Hold OK to remove one watched video from YouTube history anywhere including Videos History
- Attempts: 1/3
- Depends on: none
- Children: none

## Objective

Hold OK to remove one watched video from YouTube history anywhere including Videos History

## Done when

- [x] Hold OK to remove one watched video from YouTube history anywhere including Videos History
- [x] Applicable regression checks and docs are current

## Notes / evidence

- Write scope and exclusions: History-specific source, TV menus, account and queue projection, translations and docs only. No device or Git writes by the implementer.
- Governing references: docs/specs/youtube-source.spec.md, docs/screens/youtube-home.screen.md, docs/screens/tv-home.screen.md, docs/screens/tv-queue.screen.md.
- Evidence and artifact locations: packages/youtube-source/src/tv/actions/history.rs tests and parent Shield captures.

## Questions

Append dated questions, options, recommendations and answers.

## Attempt log

Append attempts, validations, escalations and closure per docs/agents.md.

2026-12-13 · Attempt 1 · Codex GPT-6.3 Astra implementation. Reuse signed TV History feedback for exactly one confirmed video ID and refresh progress only after success. Extend existing TV menus and add a short-OK route for INV-UI-007. Scope includes source, account worker, TV menus, queue projection, catalogue and governing docs. Parent owns hardware, Gradle and commits.

2026-12-13 · Attempt 1 checks. `cargo test --locked -p yaai-tv -p yaai-youtube-source -p yaai-i18n` passed 282 including five new removal tests. One existing full-size VOD test ignored. `cargo clippy --locked -p yaai-youtube-source -p yaai-tv -p yaai-i18n --all-targets -- -D warnings`, `cargo fmt --all -- --check`, `git diff --check`, `bin/doc-links check`, and `bin/lint` on each of the three scopes passed. Reviewed the signed menu paths against SmartTube VideoMenuPresenter and MediaServiceCore FeedbackResponse. Fixed checked access and assertion handling (BP-RUST-060, BP-TEST-015), retained confirmed edits on navigation and discarded stale view updates (BP-NAV-013). Confirm before every edit with Cancel focused (BP-FORM-022, BP-A11Y-017). No open self-review findings. Parent owns Gradle and live observations, including pointer, focus and real provider confirmation. Other surfaces scan at most twelve History pages. In History, a continuation reuses its own page cursor.

2026-12-13 independent review (Codex, base 9e6e9e4) passed Shield observations. Fresh final-rust.log and seven.log under work/releases supersede stale runs. 282 Rust tests passed, one ignored. Scoped Clippy, testDebugUnitTest, assembleRelease and assembleHousehold passed. Elgato frames in /tmp/yaai111-*.png show the test recording in Videos with channel and age, playback with 34K views, History before removal, Cancel focused and the refreshed list after a single confirmed removal. Final cards use type weight and whitespace. Device pointer checks remain unverified.

Final Shield build also removed a second test viewing from Videos recommendations. Confirmed title, Cancel default and success in /tmp/yaai111-hold2.png, confirm2 and removed2. No other entries were targeted.

Shield Manage history displayed the original neighboring videos without either test item. Mouse taps opened the selected confirmation and cancelled it, retaining the same item and focus. See /tmp/yaai111-pointer.png and /tmp/yaai111-pointerback.png. ADB mouse injection did not expose the cursor shape.

2026-12-13 fresh independent review of 9e6e9e4..1c98c4d and both removal sequences passed. Combined cleanup recorded under T-111.
