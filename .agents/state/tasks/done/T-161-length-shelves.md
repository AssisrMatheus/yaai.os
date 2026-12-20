# T-161: Running time shelves on Videos

- Goal: G3
- Agent: main Claude Fable 5.2
- Oracle: `cargo test --workspace`, `gradle -p apps/tv testDebugUnitTest assembleDebug`, `bin/doc-links check`, then Videos → Home on a signed-in TV
- Attempts: 1/3
- Depends on: none
- Children: none

## Objective

Videos → Home shows Short, Medium and Long form content shelves grouped by running time.

## Done when

- [x] Short form content holds recordings up to 15:00, Medium form content above 15:00 and under 48:00, Long form content from 48:00. Boundaries pinned by a Rust test.
- [x] The shelves follow Watch later on Videos → Home only, even when the Watch later read fails or is empty. Pinned by a Kotlin test.
- [x] Live tiles, tiles without a clock and videos already on this Home are left out. Empty shelves and failed reads stay silent.
- [x] The three headings are translated in en, fr-CA and pt-BR and appear under Settings → Shelf order → Videos.
- [x] The shelves render with real subscription videos on a signed-in device.

## Notes / evidence

- Write scope: `apps/tv/src/lengths.rs`, `apps/tv/src/youtube*`, the TV shelf Kotlin files, `packages/i18n` TV messages, the two governing docs.
- Governing references: docs/screens/youtube-home.screen.md#tv-collections, docs/specs/youtube-source.spec.md#collections.
- Evidence: ignored `work/t161/` (emulator captures).

## Questions

2026-12-20. The request named the shelves and their bounds, not their source or order. Decided: the signed-in subscription feed, because regrouping the Home feed would show every card twice against the T-106 rule of one card per video, and subscriptions are the viewer's own configured source (INV-PRODUCT-001). Order short, medium, long by default. The viewer can reorder them in Settings. Reported to the owner for correction.

## Attempt log

2026-12-20 main Claude Fable 5.2 attempt 1. Account action 56 reads at most three subscription pages, groups tiles by display clock and returns them with a `length` label. Kotlin chains it after the Watch later row (39) and maps the label to a shelf. Changed: `apps/tv/src/lengths.rs`, `lib.rs`, `youtube.rs`, `youtube/home.rs`, `youtube/ahead.rs`, `youtube_retry.rs`, `BrowseShelves.kt`, `CollectionSidebar.kt`, `HomeActivity.kt`, `ViewerSettings.kt`, `BrowseShelvesTest.kt`, `packages/i18n` TV messages and generator list, both docs.

cargo fmt --check, cargo clippy --workspace --all-targets -D warnings, cargo test --workspace (735 passed, 4 ignored), pnpm format:check, pnpm test, bin/doc-links check, `bin/lint apps/tv packages/i18n` (0 findings) passed. `pnpm lint` exits 2 on the 175 known findings under `.claude/`, none in touched files. Gradle testDebugUnitTest and assembleDebug passed. x86_64 debug build installed on the `yaai_spike_tv` emulator: Settings → Shelf order → Videos lists Watch later, Short, Medium and Long form content (work/t161/order.png). No crash log. The emulator has no YouTube grant and no Shield was attached, so the signed-in shelves are unverified. Emulator stopped.

### Validation 2026-12-20, Claude Fable 5.2 fresh session, attempt 1, PASS

Independent review passed criteria 1 to 4 against the diff and both docs and checked the read chain, cursors, bounds, index order and shelf keys. Two defects found and fixed in the same attempt: action 56 was missing from the cancellable reads in `apps/tv/src/youtube.rs`, and the queued 56 ended the Home next-page prefetch, so `presentVideos` now starts that prefetch only when the context chain has ended. Noted, not changed: 56 rereads the first subscription page instead of taking the Subscriptions prefetch.

Owner authorized a Shield data copy. The 0.3.1 release is not debuggable, so the matching debug build was installed in place on the sleeping Shield, the app data read with run-as, and the saved original APK reinstalled. The copy lives in ignored `work/shield/` and replaces the older copies. On the emulator with that data and a `-PprivateTvTest=true` debug build, Videos → Home showed Short, Medium and Long form content after the first page with clocks inside each bound (work/t161/v-short.png, v-length.png). The second Long form card played its own recording (v-play.png). No crash log.

Final diff: cargo fmt --check, clippy -D warnings, cargo test --workspace (735 passed, 4 ignored), doc-links check, `bin/lint apps/tv packages/i18n`, format:check, Gradle testDebugUnitTest and assembleDebug passed. Household APK f4fe0b8a59d141115f2aa1eaba22260e1809f2ecd91e3770a42abca509bf14e7, certificate matching the installed one, installed on the Shield at owner request while it was asleep. Not yet viewed on the Shield's HDMI output. target/debug 19384484 KiB, below the 20 GiB threshold, kept.
