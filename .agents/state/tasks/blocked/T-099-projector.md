# T-099: projector

- Goal: G3
- Agent: Codex orchestrator
- Oracle: Verify Android tests and native destinations against firmware evidence.
- Attempts: 2/3
- Depends on: none
- Children: none

## Objective

Provide projector Home settings, native inputs and keystone control based on exposed capabilities.

## Done when

- [ ] Provide projector Home settings, native inputs and keystone control based on exposed capabilities.
- [ ] Applicable regression checks and docs are current

## Notes / evidence

- Write scope and exclusions:
- Governing references:
- Evidence and artifact locations:

## Questions

Append dated questions, options, recommendations and answers.

## Attempt log

2026-12-14 Codex attempt 2. Investigate HY450 Max firmware and the missing Settings handler. Check native Settings fallback and read-only projection discovery on Android TV. Main owns TV platform code, docs, tests and records. Read-only Android API and firmware research delegated. Preserve vendor Home and calibration. Hardware acceptance still requires the projector.

Owner photo identifies Projector_20261201.110743. Authenticated status returned Android 14 SDK 34, rk3566_rgo, enabled com.android.tv.settings and com.htc.magcubicos, no general Settings handler, TV development handler and Magcubic Wi-Fi handler. Owner confirmed MANAGE_APPLICATIONS_SETTINGS opened Apps. Owner wants only the native main drawer. No separate panel added. Acknowledgement alone did not establish that launching the TV package opened the drawer.

8d9f907 preserves the default horizontal layout to unblock Android lint. b802855 adds native fallback and read-only diagnostics. Android testDebugUnitTest, lintDebug, assembleDebug, assembleDebugAndroidTest, bin/tv-release, bin/lint apps/tv and bin/doc-links check passed. TV 36 Browse passed and explicit MainSettings opened the full Android drawer. See work/t099-access. Independent review passed the incremental fallback and diagnostics. Removed the separate Apps action after review and reran tests. No open self-review findings against BP-SEC-020, BP-TEST-002, BP-TEST-005, BP-TEST-007 and BP-MOD-008. Debug 20537056 KiB retained. Physical main drawer and optics remain unverified.

2026-12-13 Codex attempt 1. Update governing docs, implement and verify in TV and associated packages.

Independent review confirmed API 30/34 compatibility by inspection. work/h99final passed unit tests and household assembly. Both ARM libraries present. Repeated final emulator Browse check after adding the private HDMI fallback, work/t99finalemu passed. Android settings drawer opens on TV 36. HY450 Control revision ddef034c27aabebf42dc3b88db65d0ccbf00a6f1 and Clean Your TV examples informed the allowlist.

Hardware verification blocked until the actual projector is reachable by ADB. Check firmware identities and accessible activities, Home selection and reboot retention, remote return, connected HDMI switching, input lag and keystone persistence. Never disable vendor Home. See docs/screens/tv-settings.screen.md.

Shield validation exposed a missing Android caller identity on the initial Home role request. Reran unit tests, household lint and build with startActivityForResult. Shield showed both launchers in the system dialog (work/features/shield/fixedchooser99.png). Cancelled, preserved default. Native drawer verified separately. Projector hardware still unavailable.

Final independent Shield validation passed on e6f1bff plus bf87fa7 with 254 native tests passed, one host-only test ignored and four instrumentation checks passed. APK hash recorded in work/features/shield/installed.log. Projector remains blocked. Debug cleanup pass 20667040 KiB, retained below threshold.
