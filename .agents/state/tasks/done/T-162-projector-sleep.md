# T-162 HY450 Max sleep timer

- Goal: G3
- Agent: main Codex Astra
- Oracle: Android tests and signed household build, inspect the installed firmware and exercise its timer over SSH.
- Attempts: 1/3
- Depends on: none
- Children: none

## Objective

Make the yaai.os Sleep timer power off the HY450 Max.

## Done when

- [x] The verified projector receives the selected hour count in seconds. Replacement and Off reach the same timer. No second shutdown on resume.
- [x] Other TVs retain the Android path. A rejected request reports failure.
- [x] Check the real timer with a short interval, record the shutdown evidence and offer the matching signed update.

## Notes / evidence

Main owns apps/tv timer, settings, manifest and tests, TV settings docs, task records and the SSH test. No changes to system apps, firmware, permissions or calibration. See docs/screens/tv-settings.screen.md and work/t162.

## Attempt log

2026-12-21 Codex Astra, attempt 1. T-099 established that Android denies REQUEST_SHUTDOWN. Follow the MagcubicOS timer on this build from selection through the firmware countdown. Check the signed build, cancellation and shutdown on the projector.

The owner wants the existing Off and 1–10 hour choices. MagcubicOS 1.0.23 exposes only 5, 10, 20 and 60 minutes plus Off. Its PowerActivity passes arbitrary seconds to the system CloseDialog 2611251812 service. Confirmed on Projector_20261201.110743 with the live APK, SHA-256 62550b37b2a4f9e1f41ae8b4bdd699d261f3eefa1533e76a52cf7e2415755bbf. See work/t162/manifest, TimeOffService.java and ShutDownDialog.java. REA lacked its JADX provider. Used local JADX. The service runs a foreground countdown and calls PowerManager.shutdown after a 15-second cancellation window.

At 23848770 against dd4ec3c6, the service accepted 3600, then 36000 and stopped on false/-1. Its remaining-time property stayed at 36000 after cancellation, so check the running service instead. A separate 12-second request via Termux at 19:58:49 reached zero, focused com.htc.closedialog and then Power off with mShuttingDown=true at 19:59:18. SSH disconnected. See work/t162/replace.log, shutdown.log and power.log. Android staged the matching signed update before power-off. The installer still required a viewer with the remote. No claim of app-originated device shutdown yet.

The new unit test initially failed to compile against the missing adapter. The first emulator run reached a stale connected YouTube expectation. 63d342ec pins the existing Change channel action. 4080550c adds failure copy including the Android resource table, missing from the intermediate build. Android testDebugUnitTest, assembleHousehold -PtvPublication=true, assembleDebug, assembleDebugAndroidTest and lintDebug passed. TV 36 Browse passed with fake service requests and failures, Guest selected 2 hours and Off by remote. See work/t162/build.log, emu.log, two-hours.png, off.png and update.sha256. The APK omits the private registration like the installed release and keeps its signing key and version.

cargo test --locked --workspace passed 735 with four ignored. cargo fmt --all -- --check, Clippy for yaai-i18n, pnpm format:check, bin/lint apps/tv, bin/doc-links check and git diff --check passed. pnpm lint reports 175 existing findings under .claude/skills. Self-review checked BP-SEC-020, BP-STATE-013, BP-TEST-005, BP-TEST-007, BP-NAV-012 and BP-I18N-001. A failed Off needed a timer change message instead of a shutdown error. Fixed in all three locales. No open findings.

### Validation 2026-12-21 Codex Astra attempt 1 PASS

Independent review of dd4ec3c6..23848770 confirmed the app’s original durations, service contract, local expiry suppression, refusal handling, Android fallback on other devices, device shutdown evidence and signed APK transfer. Installation and an app-originated shutdown on the projector remain separate checks. The owner can turn the projector back on.

Closed 2026-12-21. pnpm test, pnpm typecheck and cargo clippy --workspace --all-targets -- -D warnings passed. Cargo metadata confirmed the private target and build directories. Retained target/debug at 20274288 KiB.
