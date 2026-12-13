# Vision carousel edges

T-065 accepted. T-003 and T-051 continue. Previous handoff 2026-12-12-vision-collections.md. No owner action, running jobs or push.

3b90787 extends the closed-list viewport and restores focus during layout. ee52139 retains thumbnails across remounts before width is known. Independent review passed. No change to playback or provider reads beyond keeping the visible artwork requests.

## Device evidence

See work/vision/t65. Android TV 36 x86_64 yaai_spike_tv first. Temporary instrumentation Second.kt and SecondReduced.kt used local feed results. Both passed, including visible artwork requests, range ends, Back and focus, with reduced motion and 125% text in the second run. Removed instrumentation and stopped the AVD. The repacked debug APK and final Gradle debug APK have identical concatenated classes*.dex SHA-256 11d5eb75afebec61af956ef81036c43ee22231987facfc4ff1d3a14ccab4c3a8.

Household and installed Shield APK match 1b31f881a3282ffe8de7d7911a51ff29eaeba589d281f549dccc6149d1929768. Same signer, in-place update. Elgato 720p SDR sh-f1 through sh-f6 show the same insets and both edge previews. fBack.mp4 and fSlide2.jpg verify the sidebar masks the row during the slide. The first still after capture was black. Retried with sh-fBack2. Compare sh-fAgain with sh-f6. sh-fLeft5 through sh-fLeft1 verify reverse travel to the start. Returned to the fourth YouTube recommendation, sh-fRestore4.

## Review and checks

Changes review covered BP-NAV-012, BP-MOTION-006/010, BP-STATE-005 and BP-TEST-005/007. Corrected offscreen focus after re-entry and premature eviction of visible thumbnails. No open findings on the diff. Gradle debug, test APK, household, lintDebug and 124 unit tests passed. Final pnpm format check, typecheck, tests, staged lint and doc links passed. Workspace lint still reports 175 unchanged findings in .claude/skills (51 emil-fix-layout-shift, 124 emil-package-my-work). See final-* logs. Private target/debug 20135208 KiB below cleanup threshold.
