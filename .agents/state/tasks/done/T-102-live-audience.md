# T-102: Live audience across TV

- Goal: G3
- Agent: main
- Oracle: YouTube tile tests, TV stream checks and player metadata
- Attempts: 1/3
- Depends on: none
- Children: none

## Objective

Show live audiences consistently from Live and Videos.

## Done when

- [x] Confirmed YouTube broadcasts show audience at startup and in red thumbnail badges like Twitch, with Live fallback.
- [x] Recordings retain their metadata. Playback refresh follows the current stream from either tab.
- [x] Applicable regression checks and docs are current.

## Notes / evidence

- Write scope: youtube-source TV parser and TV presentation, governing docs and tests. Evidence in work/live102.

## Questions

None.

## Attempt log

1. Main owns implementation. Reuse broadcast polling and the red live token.

2026-12-13 Codex Astra, attempt 1 on 608a48c, implemented in 7bc2780. Preserved YouTube audience runs and verified primary live watch metadata. Both tabs use the live colour and show the channel with the count at startup. Checked MediaServiceCore TV subscriptions and next responses.

- cargo fmt --all -- --check, cargo clippy -p yaai-youtube-source -p yaai-tv --all-targets -- -D warnings, bin/doc-links check and git diff --check passed.
- cargo test -p yaai-youtube-source -p yaai-tv passed 239 with one unrelated VOD stress test ignored.
- gradle -p apps/tv testDebugUnitTest assembleDebug assembleDebugAndroidTest passed. Rebuilt x86_64 per Android TV runbook. Emulator DialogueCheck streams and browse passed. See work/live102/gradle.log, streams.log, tests.log and cards.png. Synthetic YouTube and Twitch rows showed rounded red counts. Real signed-in playback, large text and Shield unverified.
- Self-review against BP-RUST-059, BP-STATE-008, BP-TOKEN-005, BP-A11Y-004 and BP-TEST-005. Separated live refresh from subscription state and recording views. No open findings.
- Private target/debug measured 20984764 KiB. Idle dry run limited to private debug outputs. cargo clean --profile dev removed 43902 files, final 0 KiB.

### Validation 2026-12-13, Codex Astra, attempt 1, PASS

Fresh validator reproduced all 129 YouTube tests, reviewed both paths against 608a48c and checked emulator and build logs. Current broadcast and generation guard the shared refresh. A very long provider label can exceed the existing video thumbnail width.
