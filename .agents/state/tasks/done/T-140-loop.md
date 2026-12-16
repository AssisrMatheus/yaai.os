# T-140: Loop the Shield tour

- Goal: Review the revised Shield tour
- Agent: orchestrator
- Oracle: Decode the MP4 and animated WebP. Check the loop, menu timing and artwork.
- Attempts: 1/3
- Depends on: T-139
- Children: none

## Objective

Begin with the animated wordmark on Dusk. End one frame before that animation. Shorten the picker and vary the examples without generating UI screenshots.

## Done when

- [x] Both exports loop, show the quicker picker and retain filled examples with no third-party video.
- [x] No clock under the wordmark. No AI-generated screenshots or artwork anywhere in either export.

## Notes / evidence

Scope is .github/media, README copy if required and local work/reel. Follow docs/repo/writing.md and docs/screens/tv-screensaver.screen.md.

## Attempt log

Reusing T-139 raw clips and Hyperframes.

The owner excluded AI artwork throughout. The final film references 21 CC0 photos indexed in 2018 to 2020 and The Met's public-domain Hokusai print. Compared every still byte for byte with the downloaded file. Credits in .github/media/sources.md. No generated artwork in the exports.

Hyperframes 0.10.46 lint passed with no warnings. FFmpeg decoded 600 frames at 30 fps without audio. Compared the first and last frames of the MP4 and coalesced WebP. The title starts after the seam. The 1.05 second picker retains the focus change. Oxfmt, git diff --cached --check and bin/doc-links check passed. Changes cover media and Markdown. Cargo metadata confirmed private paths. Retained 12635824 KiB in target/debug.

### Validation 2026-12-16, Codex, attempt 1, PASS

Independent review against 52ac37cb and the staged diff verified both exports, focus timing, clock-free wordmark and all 22 source hashes. The WebP loops on its own. The MP4 needs repeat playback.
