# T-149: Keep Twitch playing during fallback

- Goal: Only try AdGuard Extra's alternative when popout fails.
- Agent: main
- Oracle: Android Twitch instrument on real video, forced failure, counted switches and rebuffer events
- Attempts: 1/3
- Depends on: T-148
- Children: none

## Objective

Keep the primary playing until a clean alternative is ready.

## Done when

- [x] A clean popout skips the second lookup. A failed popout permits one iOS site lookup.
- [x] Playback advances during a delayed replacement and failures retain the primary.
- [x] Check the emulator before Shield.

## Notes / evidence

Twitch player, adapter, tests and spec. INV-PRODUCT-001. Evidence in work/t149.

## Questions

None.

## Attempt log

1. Main implementation.

### Validation 2026-12-19, Codex, attempt 1

Independent review passed against 6c2da3f0. Reviewed the emulator evidence and the anonymous player request tests. Source comparison used AdGuard Extra 1.1.41 userscript.js lines 4434, 4693 and 5355, uBlock Origin 1.77.4 filters.min.txt lines 1718–1721 and scriptlets.js line 1123, and BetterTTV 7.7.36. AdGuard uses a series of iOS profiles. Use only site after web popout. Do not prune HLS segments or serve blanks.

Emulator-5554 x86_64 debug repack following Android TV testing. Android instrument check twitch, channel squeezie, with no flags, simulate=true alone, simulate=true stall=true, simulate=true reject=true. In work/t149/final-*.log the first two switched with no secondary lookup. Forced stall kept the original advancing for 11192 ms before switching. Rejection kept the original. All four reported zero rebuffers. APK hashes in work/t149/build.sha256.

Review BP-DATA-001, BP-RUST-085/089/092, BP-TEST-006/007. Kept the temporary cache for the prepared source and rechecked its actual rendition. No open review findings. Gradle assembleDebug assembleDebugAndroidTest assembleHousehold, cargo fmt --all -- --check, cargo clippy --workspace --all-targets -- -D warnings, cargo test --workspace, pnpm format:check, pnpm typecheck, pnpm test and bin/doc-links check passed. pnpm lint still reports vendored .claude/skills.

Main verified Shield sif with the same four cases in work/t149/shield-*.log. One normal run lost its adb result and was rerun. Normal and simulated switches had no fallback. Forced stall showed 11901 ms primary progress before the fallback, rejection 5085 ms with no switch. Zero rebuffer events in the four completed checks. HDMI showed the commercial break changing to Squeezie's broadcast during forced failure. Removed test APK, installed household, matched SHA-256. The regular Live tab opened dangerlyoha. On the first open the original showed buffering while popout was pending, then iOS took over after the popout timeout. Cause uncertain. A repeat switched via popout in under three seconds. Returned to Live. No guarantee of uninterrupted playback. target/debug 20345676 KiB, below cleanup threshold.
