# T-141: Restore the Twitch category row

- Goal: Show real Twitch covers and names
- Agent: orchestrator
- Oracle: Compare the decoded category rows with the Shield recording.
- Attempts: 1/3
- Depends on: T-140
- Children: none

## Objective

Use the recorded Live categories. The owner permits the full Shield Live capture, including Following thumbnails and official covers. Keep broadcast playback and AI artwork out.

## Done when

- [x] Both exports show the five captured labels and matching covers. No broadcast playback. Credits distinguish the covers from sample stills.

## Attempt log

Use work/reel/sections.mp4 at 12 seconds. The owner requested the original Live surface after approving the covers. Use one complete frame.

The source frame matched a separate extraction by SHA-256. Decoded MP4 at 9.3 seconds and WebP frame 110 show all five covers and native labels. Hyperframes lint, FFmpeg decode, oxfmt, git diff --cached --check and bin/doc-links check passed. Cargo metadata confirmed private paths. Retained 12635824 KiB debug output.

### Validation 2026-12-16, Codex, attempt 1, PASS

Independent review verified MP4 at 9 seconds and WebP frame 108 against the source, including native truncation, thumbnails and credit scope.
