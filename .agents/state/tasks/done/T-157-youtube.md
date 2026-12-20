# T-157: Signed YouTube shelves and history

- Goal: G1
- Agent: Codex main
- Oracle: Shield SQLite on disposable emulator, signed shelf order and credits, Watch later in Videos, scoped source and TV tests for feed and history
- Attempts: 1/3
- Depends on: none
- Children: none

## Objective

Restore personalized YouTube browsing, immediate provider labels and Watch later. Check signed playback reporting.

## Done when

- [x] Verify Shield copy and Videos on emulator, preserve provider order and show available credits on first render.
- [x] Verify history handling and regression tests, docs and review.

## Notes / evidence

Main owns TV and source, docs and records. Private captures under work/t157. Owner authorized test playback. No manual account changes.

## Attempt log

2026-12-19 Codex main, attempt 1. Baseline release on Shield, standard debug on disposable emulator. SQLite integrity ok. Missing credits and absent Videos Watch later request reproduced.

Compared the two grants for the same profile via signed browse. No overlap among first 15 history IDs, Watch later first page 1 vs 15. Baseline test playback reported success and reached the first position in the current history by matching channel and duration. Previous grant restored using privateTvTest with the existing local registration. No reporting change necessary. The public APK still requires its own sign-in.

Evidence in work/t157 (only inspect named images and logs). videos.png baseline vs fixedVideos.png after about 1.3 s, fixedHistory.png vs play.png, fixedLater.png and householdLater.png after Right and four Down from Videos Home. householdVideos.png with previous registration. test.log, build.log, clippy.log, docs.log. cargo test -p yaai-youtube-source -p yaai-tv passed 305 tests, 2 ignored. Gradle testDebugUnitTest assembleDebug assembleHousehold passed. Review found a Watch later ordering issue with continuations, corrected with stable arrival order in Videos and a test.

2026-12-19 Initial validation PASS (Codex, ceb37da). Owner clarified standard build only. Continuing same attempt. Signed accounts_list offers eight choices. One channel selected with X-Goog-Pageid reproduced 15/15 history IDs from the prior registration. Additional acceptance requires choosing a channel, keeping it through restart, and verifying Watch later and playback history using the standard build.

Children T-158 and T-159. Owner requests one prompt after connection and Settings changes, Vision theme. Standard build evidence under work/t157 (only named captures/logs, no databases or scripts for reviewers). finalPicker.png on existing unchosen connection, finalFocus.png after Up, finalHome.png after OK, finalSettings.png on reopening, finalCancel.png on Back, finalRestart.png after force-stop and reopening without prompt. brandVideos.png and brandLater.png show the selected feed. Playback brandPlaying.png from brandSample.png. Signed history-check.log shows sample first on the chosen channel only and identical first 15 history IDs to the old grant, confirmed again after restart in finalHistory.png. Standard emulator and release APKs exclude tv-client.json. New Google authorization was not repeated. Existing grants exercised the shared selector. UI changed from side panel to full Vision layout after testing, no provider behavior changed. all.log and vision2.log contain tests and builds.

2026-12-19 Independent validation PASS, Codex, attempt 1. Reviewed working tree against ceb37da including new files. T-157 signed history, T-158 storage and migration, T-159 Vision picker and Settings accepted. No fresh device authorization. Scoped Rust and Android tests passed. Android-target Clippy still reports 32 errors in untouched files. Shared dev build measured 27,264,700 KiB, inspected dry run and cleaned to zero before release work.
