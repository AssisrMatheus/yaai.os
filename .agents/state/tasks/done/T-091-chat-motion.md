# T-091: chat-motion

- Goal: G3
- Agent: Codex TV team
- Oracle: cargo test -p yaai-tv, Gradle testDebugUnitTest and Shield Live checks below
- Attempts: 1/3
- Depends on: none
- Children: none

## Objective

Render exact channel spellings for om, catJAM, jah and LO. Verify animation, static fallback and closure.

## Done when

- [x] Resolve and animate channel and global BetterTTV emotes in YouTube live chat.

- [x] Render exact channel spellings for om, catJAM, jah and LO. Verify animation, static fallback and closure.
- [x] Applicable regression checks and docs are current

## Notes / evidence

- Write scope and exclusions: TV and matching contracts only.
- Governing references: docs/screens/livestreams.screen.md and docs/specs/twitch.spec.md.
- Evidence and artifact locations: work/streams.

## Questions

## Attempt log

2026-12-12 · Attempt 1 · Codex · Follow the selected 7TV set and animate visible chat images. Verify with Android instrumentation and unit tests.

Accepted at 93e5d31. The emulator and Shield each passed streams and channelEmotes. Pixel samples changed for BetterTTV SourPls and YoinkTime on YouTube, doctorDance on Twitch and 7TV om, catJAM and jah. Reduced motion kept the sample still. Closure stopped playback. The review found a cache churn risk (BP-ASSET-004 and BP-CACHE-024), fixed with eviction backoff. The owner extended animation to YouTube and its screen contract was updated. No open review findings.
