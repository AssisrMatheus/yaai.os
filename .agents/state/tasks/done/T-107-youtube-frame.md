# T-107: YouTube middle frames on Shield

- Goal: G3
- Agent: Codex orchestrator
- Oracle: Gradle TV tests, signed APK verification, Shield Videos History versus T-105, library and live exclusions.
- Attempts: 1/3
- Depends on: none
- Children: none

## Objective

Use a middle frame on YouTube recording cards when DeArrow is on and no community thumbnail is available.

## Done when

- [x] Community artwork takes priority. Disabled, live and unrelated sources keep original behavior.
- [x] SponsorBlock is scoped to YouTube. Verify installation and History frames on Shield.

## Notes / evidence

Scope limited to YouTube card artwork, accessible titles and playback gate. See docs/screens/youtube-home.screen.md. Preserve T-106 shelf edits.

## Attempt log

2026-12-13 Codex attempt 1 at 50aaac2. Use the existing approved thumbnail transport and card request lifetime. Evidence in work/dearrow107/.

Gradle testDebugUnitTest assembleHousehold passed, 159 tests. Compared certificates and installed with adb install -r. SHA-256 matched (installed.log). history.png and final.png match work/dearrow102/middle.jpg on all six. router.txt confirms accessible title. priority.png matches work/dearrow100/reference.png. live.png shows live artwork and home.png library backdrop. No playback or settings edits. Shared build included ongoing T-106 changes, excluded from this commit. Released Shield to T-106. Private target/debug 18540392 KiB below threshold.

Self-review of the scoped changes found no open issues against BP-ASSET-004/008, BP-STATE-020/025, BP-A11Y-004 and BP-TEST-007. Checked remote navigation, return focus and image priority. No forced network failure, actual sponsor playback, large text or reduced motion test.

### Validation 2026-12-13, Codex Astra, attempt 1, PASS

Independent review of 50aaac2..3beaead verified six matches, priority and exclusion captures, accessible title, provider guards, Gradle results, APK digest and certificates. Closed.
