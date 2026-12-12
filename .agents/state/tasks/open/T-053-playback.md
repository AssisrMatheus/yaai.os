# T-053: Playback clock and contextual navigation

- Goal: G3
- Agent: Codex GPT-6.3 Astra
- Oracle: Android unit tests and playback remote checks on Shield by orchestrator
- Attempts: 0/3
- Depends on: none
- Children: none

## Objective

Repair frozen video and audio progress and give Down meaningful contextual queue and related choices.

## Done when

- [ ] Visible time, buffer and playback position track Media3 without rebuilding actions. Seeking, lyrics and pause work.
- [ ] Down reaches real playable contextual choices for audio and video. Back restores context. No unsolicited suggestions.
- [ ] Docs and regression tests pass. Parent verifies hardware.

## Notes / evidence

Playback Kotlin, playback resources and playback screen docs only. Parent owns shared resource files and non-playback HomeActivity.

## Questions

None.

## Attempt log

Attempt 1 delegated. Parent logs.
Job bf5947d9-91dc-4ba6-80f4-5abaf49d8da0, Codex gpt-6.3-astra medium.

### Validation 2026-12-12, Antigravity Opus 5.5 medium, attempt 1, FAIL

80f7671f-4264-4f47-84c5-41fd7573fea5 reviewed through fe1f3b7. Clock, pause, seek and return passed.
Missing sibling and queue activation captures, lyrics through Down/Back. Avoid generic activation and
unscoped artist matches. Queue metadata has occurrence, title and provider but no art key.
Attempt 2. Direct dispatch by item type. Test actual tracks, queue and restoration.
