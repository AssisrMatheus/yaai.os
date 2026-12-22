# T-163 Android TV sleep timer and HDMI-CEC

- Agent: main Codex Astra
- Oracle: timer tests, Android builds, CEC and power diagnostics on the Shield, signed package checks on both devices.
- Attempts: 1/3
- Depends on: T-162
- Children: none

## Objective

Turn off the attached TV via HDMI-CEC at timer expiry, support the Shield and other Android TVs, and deploy to the Shield and projector.

## Done when

- [x] Keep the 1–10 hour choices, cancellation, replacement and single expiry. Keep the verified HY450 Max route.
- [x] Use the TV power control path on Android playback devices and identify hardware or permission limits.
- [ ] Verify both signed installations and record the observed power and CEC results.

## Notes / evidence

Main owns TV settings, platform code, tests, required messages and documentation. Use work/t163 for device evidence. No firmware replacements.

## Attempt log

2026-12-21 Codex Astra attempt 1. Identify firmware CEC roles and power APIs, enable ADB over SSH for the projector and verify each installation. The projector reports HDMI device type 0 and no available CEC device. The Shield advertises the Android TV remote service. Both require normal debugging confirmation.

Owner chose normal Shield sleep and TV standby, full projector shutdown, the existing durations and SmartTube-style YouTube discovery on both devices. Owner authorized the Shield accessibility service and the live CEC check including the inactive input. Projector firmware disables ADB. The owner cannot reach the remote for the update right now.

2026-12-21 attempt 1 continued. Code and docs 9d3caca3..b034cff8. Added Android player screen lock with a system-bound service and no input or screen monitoring. Kept the verified firmware path. See work/t163. Android Gradle testDebugUnitTest assembleHousehold assembleDebug assembleDebugAndroidTest lintDebug with -PtvPublication=true passed in rebuild.log. Browse passed on the console. The initial browse.log was empty. The emulator slept on expiry and cleared the timer (emu-sleep.log). Cancel keeps Off checked and Settings opens Accessibility (cancel.png, accessibility.png). On hardware before the checkmark-only correction, shield-sleep.log and hdmi-after.txt show accessibility sleep without TV standby on a different HDMI input. shield-active.log and hdmi-active.txt show sleep 8 ms after the prepared deadline and outgoing BF:36 at 20:43:18.600 on the active input. No physical panel observation.

The same signed dual-ARM build omits assets/tv-client.json, preserving local grants. update.sha256, shield-updated.log and projector-confirm.log show the final APK installed on Shield with the service bound, no test APK, and staged on the projector with install_confirm_question_update visible. Projector still runs its previous APK. Its adbd was stopped again. The owner will need to accept Android's Update on the device before installation can be verified.

Self-review BP-STATE-027 found the Android list checked an unsaved hour after cancellation. Fixed the saved checkmark and verified on the emulator. Reviewed BP-SEC-020, BP-STATE-013, BP-TEST-005, BP-TEST-007, BP-NAV-012, BP-A11Y-028 and BP-I18N-001. No open code findings. Cargo workspace tests 735 passed, 4 ignored. Cargo fmt, workspace Clippy, bin/lint apps/tv, bin/doc-links check, git diff --check, pnpm format:check, typecheck and test passed. pnpm lint reports the same 175 existing .claude/skills findings. Cargo metadata confirmed local build and target directories. Retained target/debug at 20263924 KiB. Emulator stopped. Independent validation requested with Antigravity Opus 5.5 medium.

### Validation 2026-12-21 Antigravity Claude Opus 5.5 medium, attempt 1, FAIL

Independent read-only review of 9d3caca3..b034cff8 accepted the timer and power criteria. The third criterion still requires an installed projector hash. Staged 6bdc9e5e, installed c67c122a. No blocking code findings. The fixture sets private deadline keys to keep the test out of production. Android owns the service binding and clears the connection on unbind. The hardware test ran before the checkmark change. The TV panel was outside the observation path.

Rechecked evidence. The first browse log redirection missed instrumentation output. The Android TV 36 emulator ran Browse again on the matching APKs. See work/t163/browse-recheck.log, emu-local.log and emu-hashes.log. Five timer classes match between hardware-tested and final builds using apkanalyzer dex code and cmp. See timer-bytecode.log. In registration.log the installed projector APK and final Shield APK omit assets/tv-client.json and have identical YouTubeRegistration companion disassembly. The earlier Shield APK included a private client. This establishes default SmartTube discovery, not a live sign-in. Emulator stopped again.

Next attempt needs the owner to accept the staged system update via the projector remote. Verify the installed APK and app timer directly, then revalidate the outstanding deployment criterion. Do not retry disabled ADB.
