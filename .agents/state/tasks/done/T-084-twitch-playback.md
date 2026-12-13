# T-084: twitch-playback

- Goal: G3
- Agent: Codex TV team
- Oracle: cargo test -p yaai-tv, Gradle testDebugUnitTest and Shield Live checks below
- Attempts: 1/3
- Depends on: none
- Children: none

## Objective

Watch an authorized public Twitch stream with native controls and chat, with no external launch.

## Done when

- [x] Watch an authorized public Twitch stream with native controls and chat, with no external launch.
- [x] Applicable regression checks and docs are current

## Notes / evidence

- Write scope and exclusions: TV and matching contracts only.
- Governing references: docs/screens/livestreams.screen.md and docs/specs/twitch.spec.md.
- Evidence and artifact locations: work/streams.

## Questions

2026-12-12. Owner explicitly accepts provider-inserted ads in requested Twitch playback when ad-free delivery is unavailable. Keep every other surface ad-free.

## Attempt log

2026-12-12 · Attempt 1 · Codex · twitch-playback in apps/tv. See work/streams/shield and Live handoff.

2026-12-12 · Codex independent validation PASS. Public Twitch channel grant and Usher HLS, including stitched breaks per owner. Shield ran native playback in os.yaai.tv, chat, pause, resume and return. See directplaying, streammenu4 and longcheck4. Earlier behind-window failure prompted bounded Media3 recovery. Occasional buffering remains. The recovery error itself was not deliberately injected. Evidence under work/streams.
