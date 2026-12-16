# T-139: Android TV README and Shield tour

- Goal: Review the TV experience before installing
- Agent: orchestrator
- Oracle: Inspect README links, research table and decoded tour beside Shield clips.
- Attempts: 1/3
- Depends on: none
- Children: none

## Objective

Use reference READMEs and two Shield profiles to introduce yaai.os to viewers.

## Done when

- [x] Short README links to the build and a tour. Research covers audience, sections and repeated elements.
- [x] Show both profiles, navigation, guide, settings, player and screensaver. Remove source media and audio. Qualify speed and format claims.

## Notes / evidence

README.md and media only. See docs/repo/writing.md and apps/tv/README.md. Keep originals in work/reel.

## Attempt log

Captured with Elgato. Compare 12 repositories, compose in Hyperframes, verify decoded output before review.

### Validation 2026-12-16, Codex, attempt 1, PASS

The independent validator checked the staged README and media against 0a0a6d61, local links, release, 12 references and decoded MP4 and WebP samples. Replaced the general speed claim with a specific action. After validation, the orchestrator checked the final timing sentence against work/reel/profiles.mp4 at 60 fps. At 4.7 s plus 4 frames the picker remains. Frame 5 shows Opening library. Frame 62 shows Play and frame 63 shows Resume. The 58-frame gap measures button appearance in one capture.

Hyperframes lint, FFmpeg decode, oxfmt, git diff --cached --check and bin/doc-links check passed. No shipped code changes. Cargo metadata confirmed private paths. Retained 12635824 KiB in target/debug.
