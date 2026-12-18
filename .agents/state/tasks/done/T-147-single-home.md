# T-147: single-home

- Goal: G3
- Agent: Claude orchestrator, implementing in the main session
- Oracle: Gradle TV unit tests and debug build pass. On the Shield, Home shows one view in the same shelf order on three cold opens, and Home pressed on Home lists its shelves and moves focus to the chosen one.
- Attempts: 2/3
- Depends on: none
- Children: none

## Objective

Home has one view. Pressing Home on Home lists the shelves already there and moves to the chosen shelf.

## Done when

- [x] No Home category view remains. Home pressed on Home lists the mounted shelves top to bottom and OK focuses that shelf.
- [x] Shelves without a saved position follow one fixed default order, so Home looks the same whichever source answers first.
- [x] Settings → Home categories offers only what still applies to Home shelves.
- [x] Applicable regression checks and docs are current

## Notes / evidence

- Write scope and exclusions: `apps/tv/src/main/kotlin`, `apps/tv/src/test/kotlin`, TV strings, `docs/screens`, `docs/specs/tv-prefetch.spec.md`. Rust bridge untouched.
- Governing references: `docs/screens/tv-home.screen.md`, `docs/screens/tv-settings.screen.md`.
- Evidence and artifact locations: `work/t147`.
- Owner request 2026-12-18: "there should only be one home ever. Pressing home again should only work as a shortcut for the shelves already on the home, it just scrolls to that shelve". Then deploy to the Shield, test, and push to origin for a release.

## Questions

2026-12-18. Subscriptions, Music and Recently watched were Home category views and are not Home shelves. Options: drop them from Home, or add them as shelves. Decided: drop them from Home in this task because the owner limited the menu to shelves already on Home. Subscriptions and History stay in Videos and Music stays in Library. The merged Recently watched view has no other entry. Adding these as Home shelves is a follow-up for the owner to confirm.

2026-12-18. Pinned libraries sat in the Home category menu. Decided: keep them after the shelves, since each is a shortcut the viewer created and it opens Library without changing Home.

## Attempt log

2026-12-18 Claude Fable 5.2 attempt 1, main session. Docs first: tv-home and tv-settings screen pages, old text in `docs/screens/.old/*.2026-12-18.old.md`. Removed the Home category state and its views from `HomeActivity.kt`. `homeMenu` lists `BrowseShelves.headings()` then pinned libraries and focuses the chosen shelf with `send(-4, …)`. `shelfFamily` and `rank(key, family)` in `ViewerSettings.kt` give unsaved shelves one order, used by `BrowseShelves.append` and by Settings → Shelf order. Settings → Home categories lists only resume, recent, youtube, later and pinned libraries. Dropped the unused `restore-category` message. Rust bridge untouched; its single-collection Home reads have no caller now.

Oracle: `gradle -p apps/tv testDebugUnitTest -q` exit 0. `gradle -p apps/tv assembleHousehold -q` exit 0, log `work/t147/household-build.log`. `bin/doc-links check` ok findings=0. `pnpm format:check` clean.

Shield sif, household build installed over the existing one after matching signer digests. Three cold opens (`work/t147/home1.png`, `home2.png`, `home3.png`, `sheet.png`) each showed Continue watching leading. The Home list (`menu1.png` to `menu3-end.png`) showed Continue watching, Come back to, Recently added, the YouTube shelves, Watch later, then channel groups Brasol and Canada TV each time. YouTube's own shelf names differed between opens. Choosing Recently uploaded moved focus to its first card with the row aligned (`jump1.png`). Settings → Home categories shows four sections and Shelf order → Home lists the same default order (`sheet2.png`).

Not exercised: pinned library entry in the list (none pinned on this profile), moving a shelf in Shelf order, hiding a section, the emulator.

Independent validation of attempt 1: FAIL on criterion 4, criteria 1 to 3 pass. Findings: Watch later shown as visible in Settings but absent from Home while YouTube is hidden. A profile saved with Continue watching, Recently added and YouTube all hidden gets a Home without library or account shelves. Stale text in tv-home line 34 and profile-store.spec. Channel groups could swap when one led the previous render. New tests only sorted lists. The validator also noted that `SearchPage.homeOrder` still fronts the first published title inside its shelf; that stays, tv-library.spec keeps the presented lead stable across partial updates.

2026-12-18 Claude Fable 5.2 attempt 2, main session. `homeEntries` in `ViewerSettings.kt` derives the shown sections with their stored positions: Watch later follows YouTube and a profile with every feed hidden shows all four. Home and Settings both read it, and the first toggle on such a profile stores the shown state. `insertHomeLive` keeps channel groups in creation order. `shelfSlot` holds the mount position rule. Docs state the Watch later tie, the rescue, the no-op on an empty list and what TV reads from stored categories. Tests added for `shelfSlot` and `homeEntries`.

Oracle: `gradle -p apps/tv testDebugUnitTest assembleHousehold -q` exit 0. `bin/doc-links check` ok findings=0. `pnpm format:check` clean. `cargo fmt --all -- --check` exit 0. `pnpm lint` fails only on vendored files under `.claude/skills/`.

Shield, rebuilt household APK from this tree installed 18:45. In Settings → Shelf order → Home, moved Recently added up twice (`work/t147/sheet3.png`). After a cold open Recently added leads Home and the Home list, followed by Continue watching, Come back to and the rest in default order. That saved order was left on the owner profile.

Not exercised: pinned library entry, hiding a section on the device, the all-hidden profile on the device, the emulator.

Independent attempt 2 PASS on all four criteria by a fresh validator: `gradle -p apps/tv testDebugUnitTest -q` exit 0, `bin/doc-links check` ok findings=0, first-validation findings confirmed resolved. Minor findings: pinned libraries separated by a section could not be moved, and rows without a choice still showed a chevron. Both fixed after validation in `manage` and covered by a rerun of the unit tests and doc links, not by a third validation. Left as is: Home categories lists sections in stored order, and a YouTube shelf named Continue watching reads the same as the library one.

2026-12-18 closure. Accepted. Limits: Subscriptions, Music and Recently watched have no Home entry until the owner decides whether they become Home shelves. The single-collection Home reads in the Rust bridge have no caller. Device checks not run: pinned library entry, hiding a section, the all-hidden profile, the emulator.

Debug cleanup pass 18112872 KiB, retained below threshold.
