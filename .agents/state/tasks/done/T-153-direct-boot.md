# T-153 Direct Boot Home

- Agent: main Codex Astra
- Attempts: 1/3
- Depends on: none
- Children: none

## Done when

- Keep the existing Home component eligible before unlock and postpone profile access until unlock.
- Check startup with Home selected across a disposable TV emulator reboot.
- Verify the projector resolver before and after installation. Keep stock tools enabled.

## Attempt log

2026-12-19 main Codex Astra. Android launched Home three seconds before user unlock, when only MagcubicOS and FallbackHome qualified. Compare direct-boot-aware and normal HOME resolution. See work/t153.

### Validation 2026-12-19 Codex Astra attempt 1

Reviewed f5fcfc3e. The first instrumentation compile had a duplicate local name. Renamed the query to homeIntent and rebuilt. Gradle assembleHousehold assembleDebug assembleDebugAndroidTest, browse instrumentation, bin/doc-links check, bin/lint apps/tv, pnpm format:check and git diff --check passed. Full pnpm lint still reports 175 findings confined to .claude/skills. BP-STATE-003, BP-TEST-007 and BP-NAV-012 checked, no open findings.

Two emulator reboots started Home before unlock. The isolated Android TV 36 AVD had the Google launcher disabled to select yaai.os because Google had a higher priority. No changes to the shared emulator. In work/t153/reboot.log Home resumed at 15:35:49, user unlocked at 15:35:56, then Home resumed again. ready.png shows the normal interface. On the second boot, early.png caught the OS boot animation over the activity. No claim that the mark was visible.

The projector previously selected MagcubicOS for MATCH_DIRECT_BOOT_AWARE and yaai.os with both flags. After installing the signed APK, both resolve to os.yaai.tv/.HomeActivity. The stock package remains enabled. Compare work/t153/before.log, after.log, update.sha256 and installed.log. The default is saved with mAlways=true. Debug artifacts retained at 20387828 KiB.

Independent review PASS for both emulator boots, the APK match and both hardware resolver checks. Physical cold start still unverified.
