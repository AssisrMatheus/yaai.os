# T-144: Shelf edge previews

- Goal: G3
- Agent: Claude Fable 5.2 orchestrator
- Oracle: On Shield Videos, enter the Home collection and press Right past the fourth card. Expect a clipped card at both screen edges and a clipped fifth card on untouched rows.
- Attempts: 1/3
- Depends on: none
- Children: none

## Objective

Show the clipped neighbouring card at either screen edge again and fill short carousels far enough to show it.

## Done when

- [x] A scrolled carousel shows part of the preceding and next card at the screen edges
- [x] A carousel with more results shows a clipped next card before focus reaches it
- [x] Applicable regression checks and docs are current

## Notes / evidence

- Write scope and exclusions: Android shelves, Home layout, instrumented shelf check and the TV Home screen doc.
- Governing references: tv-home For you and Library.
- Evidence and artifact locations: work/t144. c.png is the failure on 0.1.10. h, k, m and n show the fix.

## Questions

## Attempt log

2026-12-18 attempt 1, Claude Fable 5.2 orchestrator. The browse wrapper added in cbcfbfb0 sat inside a content root that still clipped children, so rows extended into the screen margins were cut at the content inset. Set clipChildren false on the root. YouTube returns four cards per shelf, so each carousel near focus with at most the displayed columns now fetches its next page once. Changed home.xml, BrowseShelves.kt, HomeActivity.kt, BrowseCheck.kt and tv-home.screen.md. `gradle -p apps/tv assembleHousehold testDebugUnitTest compileDebugAndroidTestKotlin` passed. `bin/doc-links check` and `pnpm format:check` passed. `pnpm lint` fails identically on the clean tree from untracked design skills behind the Claude symlink. Household build installed on Shield sif over 0.1.10 with a matching certificate. Elgato showed both edge previews, a clipped fifth card on untouched rows and an aligned final card. The instrumented BrowseCheck compiled and was not run on a device. Independent validation not run. target/debug measured 2.7 GiB, below the cleanup threshold.
