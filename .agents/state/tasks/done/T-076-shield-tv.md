# T-076: Shield TV playback and stream badges

- Goal: G3
- Agent: orchestrator with exclusive Shield and capture
- Oracle: household APK, Android unit tests, Elgato HDMI, installed APK checksum
- Attempts: 1/3
- Depends on: T-072
- Children: none

## Objective

Install in place, verify account and guide playback, fix the hidden time needle and identify the tuned stream on the TV.

## Done when

- [x] Verify in-place update and saved source after restart.
- [x] Verify live video, audio in PCM capture mode, guide marker and stream badges.
- [x] Check tests and documentation.

## Notes / evidence

See docs/screens/live-tv.screen.md, docs/specs/live-tv.spec.md, work/live/shield. Never export login details or include setup captures.

## Attempt log

2026-12-12. Original APK SHA-256 43003c38a2765effa4ab9b52a61fa625c18f46a0b3d1227818efd8500239f4f4. Kept the signing key and app data. The provider returned 24,743 grouped channels. Time needle fix 640768b. Evidence includes needle-compact.png, needle-full.png, compact.png and simple.png. Hardware 3840×2160 HEVC metrics. Elgato stereo cannot capture encoded Dolby Digital Plus. With temporary PCM and a fresh tune pcm2.wav measured mean -25.1 dB and peak -9.5 dB. Restored encoded_surround_output to unset.

The final household build was installed over the provisioned app with adb install -r. After restart I selected Matheus and opened TV. The saved account restored without a form and returned the lineup. See work/live/shield/installed.txt for the device and local checksum comparison, badges-compact.png, badges-panel.png, badges-switcher.png and badges-cbc.png for post-restart playback and tuning. The second station changed the reported format from 4K to 720p and from Dolby Digital Plus to AAC.

Shield validation passed independently. Commit e49c6b2 identified decoded stream formats. 130 Android tests passed. A later in-place update for T-079 preserves the same profile.

2026-12-12 accepted by the orchestrator. Independent checks and integration evidence in handoff/2026-12-12-shield-live-tv.md. Shared private debug target measured 18,031,300 KiB, below threshold. Kept the warm build.
