# T-108: TV YouTube community preferences

- Goal: G3
- Agent: Codex orchestrator
- Oracle: Android unit tests for title formatting and timed actions, Rust response fixtures, signed Shield History and playback check
- Attempts: 2/3
- Depends on: none
- Children: none

## Objective

Apply the supplied DeArrow title formatting and SponsorBlock playback preferences to opted-in TV YouTube recordings.

## Done when

- [x] Original and submitted titles use sentence case without emoji, preserving protected terms and readable fallbacks.
- [x] Only sponsors and self-promotion skip or mute. Muting is temporary. Show a quiet four-second skip confirmation and duration without skipped time.
- [x] Verify YouTube-only gates, tests, installation and hardware evidence.

## Notes / evidence

No authoring tools per owner. See docs/screens/youtube-home.screen.md, docs/screens/youtube-playback-controls.screen.md and docs/specs/youtube-source.spec.md.

## Attempt log

2026-12-13 Codex attempt 1 on bdd2d4b. Keep desktop policy separate. Use existing TV opt-ins and player clock. Evidence under work/community108.

### Validation 2026-12-13, Codex, attempt 1, FAIL

- Working changes on bdd2d4b. Independent validator reproduced retained star and clock emoji and a lowercase initial contraction in compiled Kotlin. SponsorBlock and device evidence passed.
- Signed build b1542235. Home and History in homefirst.png and histfinal.png. Actual History playback of XJ351LOvpf0 in paid.mp4 and selfpromo.mp4 reached 12:10 and 42:08, with notice and adjusted duration 59:45. Returned to 35:02 in resume.log.

### Attempt 2

Added missing symbols and prioritized sentence initials before possessives. Both regression examples covered. Playback unchanged.

### Validation 2026-12-13, Codex, attempt 2, PASS

- Independent review against bdd2d4b verified the two regressions, eight Kotlin tests and nine Rust community tests. Signed build 93e5d755. Hardware Home recommendation in fromhome.mp4 reached 07:29 with adjusted duration 39:11. Temporary spacing revision at 39c71e7 superseded by the subsequent owner request.
- Additional acceptance criterion from owner. Keep top-right placement even if titles overlap and leave the controls hidden across an automatic seek. Test signed APK from Videos Home with no remote input through the skip.

### Playback follow-up at 277bfd8

- Signed household APK 32f3e028 matched the installed Shield package. Gradle testDebugUnitTest, assembleDebug, assembleDebugAndroidTest and assembleHousehold passed, 168 unit tests. See quietbuild.log and installed.log.
- Videos Home on the Shield, first office recommendation. Seek before the first band, play, no further input until recording ended. quiet.mp4 shows the top-right notice alone at seconds 8–12. See quietHome.png and quiet.png. The recommendation entered History.
- Rust tests passed for yaai-youtube-source (130) and yaai-i18n (30), Clippy with warnings denied on those crates and yaai-tv, cargo fmt and doc-links passed. Code review covered BP-STATE-020, BP-A11Y-004, BP-RUST-003/044/092, BP-TEST-007 and BP-I18N-001. Added title regression cases and checked quiet seek state, errors and user cancellation. No open findings. Mute-only timing covered offline. No live mute example.
- Cargo target and build directory both target. Debug size 18946168 KiB below cleanup threshold.

### Validation 2026-12-13, Codex, attempt 2 follow-up, PASS

Independent reviewer sampled quiet.mp4 every half second from 7–13 seconds, confirmed notice-only display, preserved deadline and matching installed hash for 277bfd8. Left on Videos Home (homeDone.png).
