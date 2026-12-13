# T-080: livestreams

- Goal: G3
- Agent: livestreams implementation
- Oracle: cargo test -p yaai-tv and Android unit tests, see objective
- Attempts: 2/3
- Depends on: none
- Children: T-081, T-082, T-083

## Objective

Implement livestreams for Vision Live.

## Done when

- [x] livestreams meets the contract in docs/screens/livestreams.screen.md
- [x] Applicable regression checks and docs are current

## Notes / evidence

- Write scope and exclusions: TV host and its contracts, no changes to other apps.
- Governing references: docs/screens/livestreams.screen.md, docs/specs/twitch.spec.md and docs/specs/twitch-chat.spec.md.
- Evidence and artifact locations: work/streams and the Live handoff.

## Questions

## Attempt log

2026-12-12 attempt 1, Codex. Integrate navigation, parallel source reads, device pairing and playback. Evidence in work/streams. Emulator fixture passed. Live provider grants and authorized native Twitch playback unavailable.

2026-12-12 validation 1, Codex, FAIL. Retry lost the queued Live ID. Attempt 2 retains the item, adds local recent return targets alongside provider history and checks the configured activation flow.

2026-12-12 attempt 2, Codex. Retained the queued broadcast for retry and preserved playback identity on return. Mirrored the SmartTV Client device flow. Twitch activation displayed through polling, then cancelled without authorizing a viewer. Scoped public client ID supplied locally. No provider credentials in source.

Independent validation PASS, Codex, ffc5c59 working tree before commit. Verified retry by inspection, recent order tests, device code prompt and emulator fixture. See handoff for limits. Code review addressed BP-STATE-013 late game responses and BP-STATE-025 return focus. The emulator fixture covers large text and reduced motion. Combined cleanup measured 19,222,648 KiB under target/debug. Kept warm.
