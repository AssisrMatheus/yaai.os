# T-103: Verify live audience on Shield

- Goal: G3
- Agent: main
- Oracle: Install debug APK on Shield, inspect HDMI thumbnails and same broadcast playback from Live and Videos.
- Attempts: 1/3
- Depends on: T-102
- Children: none

## Objective

Validate the committed audience change on the physical TV.

## Done when

- [x] Installed APK matches checkout.
- [x] Live and Videos confirm red counts and player audience on Shield.
- [x] Inspect a refresh during playback.

## Notes / evidence

Device verification and work/live103 captures.

## Questions

None.

## Attempt log

1. Codex, build be5ccc1 and check via ADB and Elgato.

2026-12-13, Codex. Clean be5ccc1, feature 7bc2780. gradle -p apps/tv assembleDebug passed. adb install -r -t succeeded on SHIELD Android TV sif. Local and installed SHA-256 both 3cbcdb86fcf38c2e02e4b7f14985d712b47d0747133677b65bd5daad3907146c. Build log in work/live102/shield-build.log, hash and HDMI frames under work/live103.

- Live > Live on YouTube. live.png and ytcard.png show red Twitch and YouTube counts alongside Live fallbacks. PGL showed 244K at startup, then playback failed (playing2.png). No cause established.
- Temporary Window, Toronto Pearson. more.png and toronto.png show 495 watching. toronto2.png at 08:48:50 shows 465, toronto4.png at 08:49:23 shows 471 on the same broadcast.
- Videos > Lives. vcard.png shows 468 in red on the same broadcast. vstart.png and vplay.png show 468, vplay2.png shows 448 after playback starts.
- vrefresh.png shows 471 after a further 30 seconds. Tomorrowland displayed Live on both tabs and no audience in playback over 38 seconds (missing.png through missing6.png). Raw response unavailable. Stopped playback on Videos > Lives (stopped.png). Private target/debug 2880812 KiB, below threshold. T-104 active separately.

### Validation 2026-12-13, Codex GPT-6, attempt 1, PASS

Independent review confirmed APK hashes, red Twitch and YouTube counts, unbadged categories, playback startup and refresh on both routes from the Toronto captures. No Twitch playback or exact timing check.
