# T-152 One-touch calibration

- Agent: main Codex Astra
- Attempts: 1/3
- Depends on: none
- Children: none

## Done when

- Replace Intelligent calibration in yaai.os with one press on the verified MagcubicOS build.
- Verify no maintenance activity, no request during discovery, no repeat while busy and recovery on refusal.
- Build and offer the signed update. The owner will test the physical action.

## Attempt log

2026-12-19 main Codex Astra. Compared MagcubicOS ProjectActivity and the firmware PhoneWindowManager motor routine. The separate keystone broadcast does not perform this action. Evidence in work/t152 and work/t150.

### Validation 2026-12-19 Codex Astra attempt 1

PASS at 526bd2a2 for implementation and delivery to the package installer. The independent reviewer checked ProjectActivity.java line 299 and work/t152/policy.java line 1042. The launcher sends only the start request, never clears the flag, and cancels queued work on exit. No maintenance shortcut. Physical calibration reserved for owner.

Gradle assembleHousehold assembleDebug assembleDebugAndroidTest passed. Emulator Guest build, Android browse instrumentation passed for supported, absent, pending, running, rejected and idle states with a fake submission. No hardware action. bin/lint apps/tv, cargo test --locked -p yaai-i18n, pnpm format:check, bin/doc-links check and git diff --check passed. pnpm lint reported 175 existing findings in .claude/skills. BP-STATE-003, BP-TEST-007, BP-UI-019 and BP-I18N-001 review clear. Signed APK staged with matching SHA-256 in work/t152/update.sha256. Emulator stopped. target/debug 20387824 KiB retained.

Installed APK matched work/t152/update.sha256. Home remained yaai.os. See work/t152/installed.log.
