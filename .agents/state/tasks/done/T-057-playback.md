# T-057: Vision playback

- Goal: G3
- Agent: playback implementer
- Oracle: TV unit tests and interaction review against the assignment
- Attempts: 3/3
- Depends on: none
- Children: none

## Objective

Vision playback per assignment in mailbox.

## Done when

- [x] All assigned interactions meet mailbox criteria
- [x] Applicable regression checks and docs are current

## Notes / evidence

- Write scope and exclusions:
- Governing references:
- Evidence and artifact locations:

## Questions

Append dated questions, options, recommendations and answers.

## Attempt log

Append attempts, validations, escalations and closure per docs/agents.md.

2026-12-12 attempt 1, Codex Astra. Extend worker lyric frames, mount a single thread inline, read provider continuations on explicit chat open. Parent granted recording layout, lyric Rust and bridge, live chat modules, locales and playback actions. Exercise Rust cue boundaries, chat fixtures, Android tests and six-key playback on Shield via parent.

- [Apple TV Now Playing and timed lyrics](https://support.apple.com/en-ca/guide/tv/atvbef12564e/tvos)
- [Apple Music for iOS on Mobbin, visual emphasis across timed phrases](https://mobbin.com/screens/d36c3dea-5c6e-4088-aaed-40d79b6407e3?utm_source=codex&utm_medium=ai-assistant&utm_source_platform=mcp)

Source checks used SmartTube’s MediaServiceCore TV watch next conversation bar, live chat action and timed or invalidation continuation models, plus SmartTwitchTV global BetterTTV catalogue and CDN. The Android host limits BetterTTV requests to public global emote IDs. No channel or viewer data leaves for emotes. Static first frames only.

Changed Rust lyric lookup and TV library bridge, YouTube chat parser and bridge, Now Playing and gallery, Discussion with ChatEmotes, Android layouts and TV locale catalogues. Shared action 37 and playback dismissal wired with T-058 and T-059. Docs in TV library, Now Playing, YouTube Home and playback controls.
Cargo test -p yaai-player -p yaai-youtube-source passed 163 tests including doctests. Cargo test -p yaai-i18n passed 30 checks after the subtitle translation correction. Cargo clippy -p yaai-player -p yaai-youtube-source --all-targets -- -D warnings passed after T-058 fixed home module ordering. Parent testDebugUnitTest and assembleHousehold passed in work/vision/integration62.log, including both DiscussionTest checks. Scoped rustfmt, oxfmt and bin/doc-links check passed.
Self-review BP-STATE-013, BP-STATE-025, BP-PERF-016, BP-MOTION-004/010, INV-UI-007/008. Fixed view teardown, retained focus and earlier-message anchor, delayed catalogue fetch until messages arrive, bounded emote dimensions and disabled baseline measurement. Initial gallery case now advances at three seconds and respects reduced motion. Parent retains physical Shield, live provider, cursor, legibility and independent acceptance checks. Final layout and emote clamp await its next rebuild.

2026-12-12 attempt 2, Codex playback worker. Attempt 1 review at e96c61b plus working changes found that a failed vote disabled pagination, placement focus reset the reader to the newest message and the last lyric retained its neighbors at track end. Reproduce the existing YouTube Home, playback controls and Now Playing contracts in Discussion.kt and NowPlaying.kt. Pin those cases in DiscussionTest.kt. Parent owns Gradle and device verification.

Preserved the existing cursor flag on vote failure, retained the reader position through placement focus and history trimming, and keyed neighbor refresh by both phrases and cue identity. Same-cue changes snap into place. Scoped git diff --check and target/release/doc-links check passed with zero findings. Self-review covered BP-STATE-009/024/025, BP-NAV-012, BP-MOTION-004/010 and BP-TEST-005/007. Original failures established by tracing the old branches only. Parent to run testDebugUnitTest (five DiscussionTest cases), verify focus and pointer on Shield, and arrange independent revalidation.

2026-12-12 attempt 3, Codex playback worker. Parent observed Chat is unavailable on a live broadcast. Compare MediaServiceCore's TV watch context with the Rust source and test cursor parsing offline. Parent owns physical verification.

MediaServiceCore PostDataHelper.java identifies TV_LEGACY as carrying the chat key. AppClient.kt supplies its limited-animation TV watch layout. Updated docs/specs/youtube-source.spec.md and packages/youtube-source/src/tv/chat.rs for this context and the first usable continuation. The offline skips_unusable_continuations test initially returned None instead of the first usable cursor. cargo test --offline -p yaai-youtube-source passed 119 checks after correction. Clippy first caught unchecked indexing, fixed with direct JSON construction. cargo clippy --offline -p yaai-youtube-source --all-targets -- -D warnings, scoped doc-links and git diff --check passed. Full doc-links reported six pending history hashes to the parent. Self-review BP-RUST-048/060, BP-MOD-016/024 and BP-DATA-016. No viewer requests. Missing cursor on the physical broadcast remains a hypothesis until retested.

2026-12-12 PASS and closed by Codex. Attempt 3 integration. The limited-animation request produced unavailable chat in chat75.png. After escalation the playback researcher traced the modern suggestions client in WatchNextService and LiveChatApiParams. Main integrated the matching discovery and poll context, scoped emotes and moving TLS teardown off main. Independent review passed live chat at 6e841a4. See chat79.png, chatIdle79.png, toggle79b.png, idle79b.png and close79.png for actual updates, placement, badges and dismissal. Discussion and emote tests passed. See discussion67.png, replies67.png and collapseReplies67.png for inline replies. Timed lyric transition covered by tests, physical karaoke remains a T-003 device check.
