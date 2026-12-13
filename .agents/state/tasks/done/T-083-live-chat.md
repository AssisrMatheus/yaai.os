# T-083: live-chat

- Goal: G3
- Agent: live-chat implementation
- Oracle: cargo test -p yaai-tv and Android unit tests, see objective
- Attempts: 1/3
- Depends on: none
- Children: none

## Objective

Implement live-chat for Vision Live.

## Done when

- [x] live-chat meets the contract in docs/screens/livestreams.screen.md
- [x] Applicable regression checks and docs are current

## Notes / evidence

- Write scope and exclusions: TV host and its contracts, no changes to other apps.
- Governing references: docs/screens/livestreams.screen.md, docs/specs/twitch.spec.md and docs/specs/twitch-chat.spec.md.
- Evidence and artifact locations: work/streams and the Live handoff.

## Questions

## Attempt log

2026-12-12 · Attempt 1 · Codex implementation. Reuse Discussion for public read-only Twitch IRC, bounded batches and lazy channel emotes. Parent owns integration, Gradle and device oracles.

- Scope: Discussion.kt, ChatEmotes.kt, TwitchChat.kt, TwitchChatTest.kt and docs/specs/twitch-chat.spec.md. T-080 integrates HomeActivity, source IDs, docs index, Android build and device checks.
- Reused existing Discussion chat list, status, focus, animated arrivals and visual resources. A standalone room omits placement, joins anonymously and reads one bounded batch/second. Native static Twitch emotes and channel/shared/global BetterTTV fallback share the existing visible-row cache. No new credentials or strings.
- Initial focused JVM run exposed malformed emote groups with traversal-like input and stale classes on the local test compiler path. Rejected dotted emote tags, then compiled production and test sources separately so fresh classes took precedence. Existing and new focused tests passed via Kotlin 2.3.0 K2JVMCompiler and JUnitCore os.yaai.tv.TwitchChatTest os.yaai.tv.ChatEmotesTest os.yaai.tv.DiscussionTest (15 tests, work/t083 and work/t083-tests). Scoped git diff --check and bin/doc-links check docs/specs/twitch-chat.spec.md passed.
- Review BP-SEC-017, BP-DATA-001, BP-A11Y-028, BP-STATE-013, BP-PERF-016: added a 15-second join deadline, suppressed redundant waiting announcements and retained strict image allowlists. The public Twitch IRC WebSocket smoke test received ROOMSTATE for #twitch with anonymous access. Global BetterTTV and native static frames returned HTTP 200. Channel catalogue variations included no catalogue and an empty catalogue. Unverified populated channel images, Android rendering, pointer, focus and end-to-end playback. Ready for integration and independent validation.

2026-12-12 independent validation PASS, Codex, attempt 1, 5d36e78. Offline reader and emote contracts passed. No live channel image rendering evidence. Combined cleanup in T-080.
