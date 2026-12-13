# T-089: channel-emotes

- Goal: G3
- Agent: Codex TV team
- Oracle: cargo test -p yaai-tv, Gradle testDebugUnitTest and Shield Live checks below
- Attempts: 1/3
- Depends on: none
- Children: none

## Objective

Render BetterTTV channel and shared emotes within the image budget.

## Done when

- [x] Render BetterTTV channel and shared emotes within the image budget.
- [x] Applicable regression checks and docs are current

## Notes / evidence

- Write scope and exclusions: TV and matching contracts only.
- Governing references: docs/screens/livestreams.screen.md and docs/specs/twitch.spec.md.
- Evidence and artifact locations: work/streams.

## Questions

## Attempt log

2026-12-12 · Attempt 1 · Codex · channel-emotes in apps/tv. See work/streams/shield and Live handoff.

2026-12-12 · Codex independent validation PASS. BetterTTV exact words and sized PNG. Opt-in emulator instrumentation with -e channelEmotes true fetched channel and shared emotes and drew nontransparent pixels for both. See emote-check.log. Evidence under work/streams.
