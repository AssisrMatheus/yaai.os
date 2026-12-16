# T-142: Capture native fixtures for the tour

- Goal: Show the actual interface in both tour exports
- Agent: orchestrator
- Oracle: Compare decoded shots with app-rendered frames and test Live colour against the Shield.
- Attempts: 1/3
- Depends on: T-141
- Children: none

## Objective

Use production layouts and realistic fixture data in a disposable emulator build. No changes to shipped UI.

## Done when

- [x] Verify native UI, art, colour, no broadcast playback, loop and both exports.

## Attempt log

Use work/t142 and work/reel. See docs/repo/android-tv-testing.md.

The temporary debug copy in work/t142/app loaded sample data through the Android app's Home, catalog, video, guide and playback components on a read-only AVD. The native captures in work/reel/film/native replace the HTML replicas. Live comes from a direct Android screenshot of the Shield with the owner's approved Twitch thumbnails. Guest screensaver preview restored. No broadcast playback.

Hyperframes lint passed. The MP4 has 600 silent 1080p frames at 30 fps. Compared eight decoded frames with source captures. Normalized RMSE ranged from 0.0071 to 0.0149. Live measured 0.0134 in MP4 and 0.0252 in WebP against the resized source. Checked the Dusk seam in both formats. Rebuilt the interrupted WebP export and confirmed 240 frames. Oxfmt, git diff --cached --check and bin/doc-links check passed. No shipped code changed. Emulator stopped. Cargo metadata confirmed private paths and retained 12635824 KiB debug output.

### Validation 2026-12-16, Codex, attempt 1, PASS

Independent review matched nine source frames in both exports against the staged media at 416d6428. Confirmed the loop, native fixtures, Live colours and still playback imagery.
