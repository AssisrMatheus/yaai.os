# T-055: Android TV catalogue

- Goal: G3
- Agent: orchestrator
- Oracle: catalogue tests, Android resource build and language fixtures
- Attempts: 0/3
- Depends on: none
- Children: none

## Objective

Localise TV from the native message catalogue.

## Done when

- [ ] All supported locales cover TV controls, player and recovery.
- [ ] Generated Android resources follow catalogue ownership and fallback.
- [ ] Translation checks and a household build pass.

## Notes / evidence

Parent owns generation and review. Translation worker owns only non-English tv files in work/vision.

## Questions

None.

## Attempt log

Attempt 1. Translate TV strings into Canadian French and Brazilian Portuguese.
Job e0f9a341-a0ed-4251-aa8f-e038488a80f5, Claude Opus 5.5 medium.
196 messages plus geometric separator. Native catalogue tests and clippy passed, localized4 build passed.
Debug Shield fr4 and pt4 validate French and Portuguese. First preview applied override too late, fixed
with a themed context. French wordmark wrap fixed after frnav2. Keep provider titles in source language.
