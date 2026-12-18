# T-145: Search panel, cross-service results and filters

- Goal: G1
- Agent: orchestrator, main session
- Oracle: emulator `emulator-5554` with the household data copy, remote keys only, screenshots under `work/t145/`; unit tests `gradle -p apps/tv testDebugUnitTest -PprivateTvTest`, `cargo test -p yaai-youtube-source -p yaai-tv -p yaai-i18n`, `bin/doc-links check`
- Attempts: 2/3
- Depends on: none
- Children: none

## Objective

Search on TV is one panel over a dimmed page that returns household titles, YouTube videos, live videos and channels, Twitch broadcasts and TV stations, ranked by title match, with recent searches as pills and multi-select dropdown filters, as [[screens/tv-search.screen]] describes.

## Done when

- [ ] Panel matches `docs/screens/tv-search.screen.md#View`: field and Close, filter row, recent pills, divider, five-column masonry. No voice control.
- [ ] Cards use a 2:3 poster, 16:9 frame, square cover, square logo or round avatar by kind, with the origin tag in the singular (Library, Video, Live, TV) and the context fields of the View table.
- [ ] YouTube returns videos, live videos and channels. A channel opens its uploads and Back widens again.
- [ ] Order follows `#Order`. A later page lands under the grid already shown.
- [ ] Filters follow `#Filters`: Source, Tags, Channel, Duration, Uploaded, Kind, each a multi-select dropdown with All first, ranges that do not overlap, a count on a set filter.
- [ ] Focus follows `#Behaviours` with D-pad, OK and Back only, and returns to the opened card after playback.
- [ ] Settings, Edit profile offers Clear search history with a confirmation ([[screens/tv-settings.screen]]).
- [ ] Reduced motion and glass off render the panel without movement or blur respectively.
- [ ] Unit tests, Rust tests, lints and `bin/doc-links check` pass on the final diff.

## Notes / evidence

- Write scope and exclusions: `apps/tv/src/**` search, live, twitch, youtube and library bridge files, `packages/youtube-source/src/**`, `packages/i18n/**`, `docs/screens/tv-search.screen.md`, `docs/screens/tv-settings.screen.md`, `docs/specs/{live-tv,tv-library,twitch,youtube-source}.spec.md` and their `.old/` entries. Part of the diff was inherited uncommitted from an interrupted session and adopted.
- Governing references: `docs/screens/tv-search.screen.md`, `docs/screens/tv-settings.screen.md`, `docs/specs/youtube-source.spec.md`, `docs/specs/live-tv.spec.md`, `docs/specs/twitch.spec.md`, `docs/specs/tv-library.spec.md`, INV-PRODUCT-001.
- Evidence and artifact locations: `work/t145/*.png` (gitignored). `work/t145/shield/` and `work/t145/emulator/` hold account credentials and must never be read aloud, printed or committed.
- Known limits: Twitch results cannot be exercised on the emulator, because its data copy has the Twitch grant removed to protect the Shield's single-use refresh token. YouTube's TV search response carries no topic chips, so Tags lists only Twitch games and station categories. Podcasts are recognised by the word in a title or channel.

## Questions

None.

## Attempt log

### Attempt 1, 2026-12-18, orchestrator

Implemented panel, ranking, lockup parsing, filters and Clear search history. Verified on the emulator by screenshot. Household build installed on the Shield at the owner's request before validation; only the empty panel was observed there.

### Review 2026-12-18, attempt 1

`yaai-code-review` run with two fresh reviewers (Rust; Kotlin and UI). Seven findings, all fixed:

- A channel dropped uploads the search already returned. `apps/tv/src/uploads.rs` now returns every upload's position, with a test.
- Provider couplings for lockup labels, lockup channels and Helix `search/channels` recorded in the YouTube and Twitch specs.
- One shared channel identity check with named limits in `feeds.rs`, `twitch.rs` and `live.rs`.
- Left or Right on Try again could throw in `FocusFinder`. It now stays put. Not exercised: the emulator's network could not be cut to fail a search.
- A value on a range boundary opened the earlier range ("1 year ago" under months). Bounds are now exclusive, with tests in three languages.
- A sponsorship lookup dropped by a later page was stored as failed. It is asked again, and each answer redraws.
- The scrim colour is the `search_scrim` token.

Checks on the final diff: `cargo fmt --all -- --check` 0, `cargo clippy --workspace --all-targets -- -D warnings` 0, `cargo test --workspace` 0, `pnpm format:check` 0, `pnpm typecheck` 0, `pnpm test` 0, `bin/doc-links check` ok, Gradle `testDebugUnitTest lintDebug` successful. `pnpm lint` exits 2 on 175 findings, all in the vendored `emil-*` skill scripts.

Reduced motion and glass off checked on the emulator through a data copy with both preferences changed: `work/t145/m1-results.png` to `m4-closed.png`.

### Validation 2026-12-18, anthropic/claude-fable-5-2, attempt 1, FAIL

- Revision `1628201f` plus the uncommitted tree. Evidence `work/t145/val-*.png` on `emulator-5554`.
- View, cards, YouTube, order, filters, focus, Clear search history, tests and lints: PASS. Gradle 201 tests with 0 failures, cargo suites ok, `bin/doc-links check` 0 findings, `pnpm lint` 175 findings all under the vendored `emil-*` skills.
- Reduced motion and glass off: FAIL. Glass off drew an opaque sheet and the open had no rise, but with Reduce motion on each Down in the grid and Back to the field scrolled over about 13 frames. `SearchPanel.kt` never gated smooth scrolling on `motion`.
- Required correction: gate smooth scrolling on `motion` for the grid, both rows and the dropdown.
- Gaps: Twitch results and Try again not exercised. No music result on the emulator. The clear itself was cancelled, not run. Focus after a submit landed on the first card to arrive, which the doc did not specify.

### Attempt 2, 2026-12-18, orchestrator

Changed approach for the failed criterion: every scroll view in `SearchPanel.kt` takes `isSmoothScrollingEnabled` from `motion`, and Back uses `scrollTo` when it is off. A recording with Reduce motion on shows one changing frame per Down press (`work/t145/rm.mp4`). The doc now states the jump. Also closed the focus gap: after a submit, focus stays on the best match until the viewer presses a key, and the doc says so.

Rust build cleanup: `target/debug` measured 22,035,580 KiB, over the threshold. `cargo clean --profile dev` removed 42,065 files, 24.0 GiB. `target/debug` is gone and release outputs are kept.

### Validation 2026-12-18, anthropic/claude-fable-5-2, attempt 2, PASS

- Uncommitted tree on `main` at 1628201f, corrected build on `emulator-5554`. Criterion: reduced motion and glass off.
- With Reduce motion on, Down, Down and Back to the field each changed exactly one frame, six Right presses along the pills gave six changed frames, and eight Down presses in the Duration list gave eight. Evidence `work/t145/val2-grid.mp4`, `val2-pills.mp4`, `val2-dropdown.mp4`.
- The panel fades without rising and glass off draws an opaque surface (`val2-open.mp4`, `val2-04-open.png`).
- After submitting `globo` and waiting 45 s, focus was on the first card with the grid at its top (`val2-07-after45.png`).
- Gaps: the filter row never overflowed, so its sideways jump rests on code reading. A late-arriving service was not exercised for the focus claim. Required corrections: none.

### Closure 2026-12-18, PASS

Accepted on attempt 2. Household build 0.1.10 with the final diff installed on the Shield at 17:09, same signing certificate, profiles kept; the panel and the Source list were opened and closed there (`/tmp/shield-final-1.png`). Remaining limits: Twitch results and the Try again control were not exercised anywhere, no music result was seen, and searching was not run on the Shield itself. Podcasts are matched by word and Tags has no YouTube source.
