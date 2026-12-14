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

- [x] Saved options and preview work, active video stays visible and wake consumes input.
- [x] Clock and media over softly changing photos with no enlargement or blur.
- [x] Review, tests and docs pass.

## Notes / evidence

Main owns TV app, TV messages and screen docs. No device deployment beyond emulator.

## Questions

None.

## Attempt log

1. Independent review found muted Live TV preview and Off timer edge cases.
2. Treat muted playback as video and stop the timer after dismissing a manual preview. Repeat emulator checks.

Owner update during attempt 2: sample all NASA library images, with only a minimum TV source resolution filter. Recheck the new archive and playback fixes together.

Owner added Allo and a dim app fallback backdrop using the same photos and animation. Verify the independent switch, media precedence and legibility.

### Validation 2026-12-14, Codex Astra, attempt 2, PASS

Independent review accepted ba78193e through the changes committed as 1b343b39. TV build, 185 unit tests, Android lint, ICU tests and Clippy, typecheck, formatting and doc links passed. Repository lint reports existing Emil skill scripts. Self-review fixed pan travel, wake handling, muted playback and timer cancellation. The intentional opaque black overlay covers the underlying activity when offline.

Emulator 5554 at 1920×1080, Home to Settings, NASA screensaver, one minute. Frames at 53 and 57 seconds show dimming, then local clock and NASA photos. Back returned to Preview. Mouse toggled dimming and dismissed without toggling the covered row. Injected mouse input did not expose the cursor glyph. DialogueCheck screensaver=passed for simulated media. With delay Off and backdrop On, the Home photo changes behind legible controls. See work/saver-_.log, work/library-_.png and work/backdrop-*.png. No physical hardware or live account check. Cargo target and build paths private, debug 20,707,492 KiB below cleanup threshold.
