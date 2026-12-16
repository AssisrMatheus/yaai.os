# T-136 TV screensaver overlays

- Goal: G1
- Agent: main, Codex
- Oracle: Gradle TV tests and emulator DialogueCheck screensaver
- Attempts: 2/3
- Depends on: none
- Children: none

## Objective

Update the idle and Preview overlays in docs/screens/tv-screensaver.screen.md and the covered Android TV files. Leave other backdrops alone.

## Done when

- [x] Each new scene advances the 95% clock from top right via top left, bottom left and bottom right, then repeats.
- [x] Only credited NASA images show attribution. Playback details and credit stay clear of the clock.
- [x] All overlay text and symbols are translucent. Playback alternates sides, still scenes rotate without animation and delayed loads cannot pin the clock.
- [x] Screen docs and tests cover the change.

## Attempt log

2026-12-16 Main Codex attempt 1. Carry attribution with the decoded photo and update overlays on presentation. Evidence in work/t136.

Owner clarified that long-lived text should leave pixels free for changing backgrounds. Extended 95% opacity to the entire overlay, alternated playback sides, added a stalled-load timer and rotated reduced-motion scenes with cuts. Review against BP-STATE-013, BP-TOKEN-028, BP-DATA-011, BP-UI-016, BP-A11Y-018, BP-NAV-012, BP-ASSET-014, BP-I18N-001, BP-MOTION-010 and BP-TEST-019. Fixed the static reduced-motion path. Physical corner order applies in all locales. No open findings.

Gradle testDebugUnitTest assembleDebug assembleDebugAndroidTest lintDebug passed, zero lint errors. bin/doc-links check, bin/lint apps/tv and git diff --check passed. Emulator DialogueCheck screensaver=passed for metadata, placements, transparency, media and dismissal. Logs in work/t136/build.log and device2.log. Preview with animator duration scale 0 shows a still Dusk scene followed by a credited NASA photo.

Validation 2026-12-16, Claude Opus 5.5, attempt 1, FAIL. The first presented image inherited the opening deadline. Lint also found 175 issues in local untracked skill scripts via the Claude symlink.

2026-12-16 Main Codex attempt 2. Restart the timer on every presentation. A fake clock checks a 45 s first load and the next two expiry times. Reduced-motion frames first through fourth show TR, TL with NASA/JPL-Caltech, BL without credit and BR with NASA/JPL. Back returned to Preview now. Restored animator setting.

Gradle tests, debug and test assembly, lintDebug and DialogueCheck screensaver passed again (final.log and finaldevice.log). pnpm test passed 35 workspaces plus hooks and UI lab, pnpm typecheck passed. Clean copy of staged project files passed pnpm lint and pnpm format:check. The main checkout also passed bin/lint apps/tv and bin/doc-links check. Private target/debug measured 22916224 KiB. After reviewing cargo clean --profile dev --dry-run -v, removed debug outputs only, 0 KiB remaining.

2026-12-16 Independent validation PASS, Claude Opus 5.5, attempt 2. Reviewed the changed files, regression test, Gradle results, emulator logs and frames. The clock can move on black if the first load stalls beyond a minute. Accepted in 26aaa82e.
