# T-062: overlays

- Goal: G3
- Agent: overlays implementation
- Oracle: Exercise on TV emulator then Shield via Elgato
- Attempts: 1/3
- Depends on: none
- Children: none

## Objective

Dismiss playback controls first and let live chat coexist with transport, preserving modal comments.

## Done when

- [x] Dismiss playback controls first and let live chat coexist with transport, preserving modal comments
- [x] Applicable regression checks and docs are current

## Notes / evidence

## Questions

## Attempt log

2026-12-12 attempt 1, Antigravity Opus and Codex integration. Antigravity quota ended after partial transport, chat and strip work. Integrated the JNI signature, layered dismissal, idle handling and directional focus. Emulator chatSettings and comments confirmed modal separation. On Shield sh-chatOverlay, sh-chatMore, sh-chatPause, sh-chatBack, sh-noChat and sh-exitLive show live controls and three Back steps. sh-hidden, sh-pausedBlank and sh-movieReturn show paused Plex and two Back steps. See e88129d.

2026-12-12 closure. Independent Codex validation PASS on 54ebba8..dc353c3. Android and workspace checks, evidence, test limits and cleanup in handoff/2026-12-12-vision-collections.md.
