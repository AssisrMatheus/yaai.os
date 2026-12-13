# T-099: projector

- Goal: G3
- Agent: Codex orchestrator
- Oracle: Verify Android tests and native destinations against firmware evidence.
- Attempts: 1/3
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

2026-12-13 Codex attempt 1. Update governing docs, implement and verify in TV and associated packages.

Independent review confirmed API 30/34 compatibility by inspection. work/h99final passed unit tests and household assembly. Both ARM libraries present. Repeated final emulator Browse check after adding the private HDMI fallback, work/t99finalemu passed. Android settings drawer opens on TV 36. HY450 Control revision ddef034c27aabebf42dc3b88db65d0ccbf00a6f1 and Clean Your TV examples informed the allowlist.

Hardware verification blocked until the actual projector is reachable by ADB. Check firmware identities and accessible activities, Home selection and reboot retention, remote return, connected HDMI switching, input lag and keystone persistence. Never disable vendor Home. See docs/screens/tv-settings.screen.md.

Shield validation exposed a missing Android caller identity on the initial Home role request. Reran unit tests, household lint and build with startActivityForResult. Shield showed both launchers in the system dialog (work/features/shield/fixedchooser99.png). Cancelled, preserved default. Native drawer verified separately. Projector hardware still unavailable.

Final independent Shield validation passed on e6f1bff plus bf87fa7 with 254 native tests passed, one host-only test ignored and four instrumentation checks passed. APK hash recorded in work/features/shield/installed.log. Projector remains blocked. Debug cleanup pass 20667040 KiB, retained below threshold.
