# T-079: Group UI, integration and Shield verification

- Goal: G3
- Agent: tv-integration
- Oracle: TV tests and Android household build, Shield verification by parent
- Attempts: 1/3
- Depends on: none
- Children: none

## Objective

Group UI, integration and Shield verification per docs/screens/live-tv.screen.md and docs/specs/live-tv.spec.md.

## Done when

- [x] Group UI, integration and Shield verification per TV contract
- [x] Applicable regression checks and docs are current

## Notes / evidence

- Write scope and exclusions:
- Governing references:
- Evidence and artifact locations:

## Questions

Append dated questions, options, recommendations and answers.

## Attempt log

Append attempts, validations, escalations and closure per docs/agents.md.

2026-12-12 attempt 1. Changes-mode yaai-code-review covered Rust, UI, accessibility, forms, localization, UI state, playback and testing rules. Independent validation confirmed stable keys, old profiles and group windows. Fixed BP-A11Y-002 by exposing checkable membership on recycled group options. Fixed BP-UI-006 by checking Media3 seekability before enabling skip buttons, directional preview, touch or accessibility seeking. BP-UI-001 uses the same PlayerStrip feedback field for TV and YouTube. BP-FORM-022 uses a cancel-focused destructive confirmation. No open review findings.

The first 4K run exited with signal 9 during Android memory pressure. Reduced Android decoded guide budget to 32 MiB. Shield restored 24,743 stations and 4,575 with listings during a later run. Tested creating Matchday, adding two channels, filtering, watching and opening the compact guide. Evidence in work/live/shield/groups-{menu,save,dropdown,filtered,compact,paused}.png. Earlier captures showing centered feedback are superseded.

Final build 1083fbd. Verified a persisted group after in-place install, renamed it and removed only the test group. Checked the default Cancel focus, group filter and compact guide. The shared feedback sits at the lower left above the timeline and clears on recovery. See final-buffer.png, final-playing.png, final-confirm.png, final-restored.png, final-renamed.png, groups-confirm.png and final-deleted.png. Returned to Home. No forced network interruption. The Shield pass used normal motion and default size. No hardware test for screen reader, reduced motion or nonseekable VOD.

2026-12-12 accepted by the orchestrator. Independent checks and integration evidence in handoff/2026-12-12-shield-live-tv.md. Shared private debug target measured 18,031,300 KiB, below threshold. Kept the warm build.
