# T-124: TV screensaver

- Goal: Idle display
- Agent: main
- Oracle: TV unit tests and emulator preview, wake and return
- Attempts: 2/3
- Depends on: none
- Children: none

## Objective

Device settings, idle dimming and a full NASA library slideshow at TV resolution or higher with current playback.

## Done when

- [ ] Saved options and preview work, active video stays visible and wake consumes input.
- [ ] Clock and media over softly changing photos with no enlargement or blur.
- [ ] Review, tests and docs pass.

## Notes / evidence

Main owns TV app, TV messages and screen docs. No device deployment beyond emulator.

## Questions

None.

## Attempt log

1. Independent review found muted Live TV preview and Off timer edge cases.
2. Treat muted playback as video and stop the timer after dismissing a manual preview. Repeat emulator checks.

Owner update during attempt 2: sample all NASA library images, with only a minimum TV source resolution filter. Recheck the new archive and playback fixes together.

Owner added Allo and a dim app fallback backdrop using the same photos and animation. Verify the independent switch, media precedence and legibility.
