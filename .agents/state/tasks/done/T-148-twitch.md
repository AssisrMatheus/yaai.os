# T-148: Prefer clean Twitch broadcasts

- Goal: Avoid Twitch live ads when a clean stream exists
- Agent: main
- Oracle: Android playlist fixtures, live emulator and Shield
- Attempts: 1/3
- Depends on: none
- Children: none

## Objective

Probe another public player during marked breaks.

## Done when

- [x] Prefer verified clean live media and preserve the original on failure.
- [x] Exercise the emulator before installing and testing on Shield.

## Notes / evidence

TV Twitch playback, tests and spec. INV-PRODUCT-001. Evidence in work/t148.

## Questions

None.

## Attempt log

1. Main implementation.

### Validation 2026-12-19, Codex, attempt 1

Independent review passed for 266758f6 and the startup timeout follow-up 312c14f. The reviewer verified the original four device runs and the emulator recovery run. Main verified the final Shield run separately.

- Android 0.1.10 debug and debugAndroidTest on emulator-5554 (x86_64 repack per Android TV testing) then Shield sif. Run am instrument -w -e check twitch -e channel squeezie os.yaai.tv.test/os.yaai.tv.DialogueCheck, also with -e simulate true and then -e simulate true -e stall true. Simulated markers use real Twitch video. A successful run requires five seconds of advancing playback with video. Signed addresses stay out of results.
- Evidence in work/t148, including sim2, normal2, shield-sim, shield-live, emu-stall, emu-final, shield-stall and shield-final logs and APK hashes. The regular Shield Live tab also opened fps_shaka and stylishnoob4. The latter buffered and recovered. Cause unknown. Added a startup timeout and exercised recovery.
- cargo fmt --all -- --check, cargo clippy --workspace --all-targets -- -D warnings, cargo test --workspace, pnpm format:check, pnpm typecheck, pnpm test, bin/doc-links check, Gradle assembleDebug assembleDebugAndroidTest assembleHousehold passed. Full pnpm lint still reports vendored .claude/skills. The separate streams UI instrument timed out in waitFor twice after passing playlist fixtures.
- Review BP-DATA-001, BP-TEST-006/007, INV-PRODUCT-001. Fixed unbounded replacement startup. No open review findings. target/debug 20,296,644 KiB, below cleanup threshold.
