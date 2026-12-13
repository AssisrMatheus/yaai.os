# T-092: Native YouTube live emoji

- Goal: G3
- Agent: Codex
- Oracle: Android streams instrumentation on emulator and Shield
- Attempts: 1/3
- Depends on: T-091
- Children: none

## Objective

Play animated native YouTube live emoji with the shared chat renderer.

## Done when

- [x] Animated image bytes change frames in live emoji spans. Badges and reduced motion stay still.
- [x] Existing URL boundaries, image budgets and chat checks hold.

## Notes / evidence

- Write scope and exclusions: TV chat, Android checks and associated screen contract.
- Governing references: docs/screens/youtube-playback-controls.screen.md
- Evidence and artifact locations: work/streams

## Questions

## Attempt log

Attempt 1. Test native runs with a controlled GIF response. Keep one bounded read per request.

Validation 2026-12-12, attempt 1, PASS. Independent review against fa96406 found no issues. Emulator failed at frame assertion before the fix and passed after. Shield confirmed streams and channelEmotes at 5646e29. See native-red.log, native-green.log and native-shield.log in work/streams.
