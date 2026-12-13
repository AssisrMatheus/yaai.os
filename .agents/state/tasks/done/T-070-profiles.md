# T-070: TV profile identity

- Goal: G3
- Agent: orchestrator
- Oracle: Android tests and emulator profile edit, relaunch and Shield install
- Attempts: 2/3
- Depends on: none
- Children: T-071

## Objective

Remove hold hints, edit names and emoji avatars with matching primary color and show them beside viewer names.

## Done when

- [x] Old preferences load, avatar and expanded palette round-trip and appear in profile lists. Rename affects only the active ID.
- [x] Specs, tests and checks cover the change.

## Notes / evidence

Android TV, TV messages and screen docs. Evidence in work/t70.

## Questions

None.

## Attempt log

### 2026-12-12 · Attempt 1 · Codex orchestrator

Updated TV Home, Settings, Vision and i18n. Reuse the primary color preview and profile worker. Native emoji rendering stays local. Migrated hold hints out of en, fr-CA and pt-BR while keeping input handlers. Evidence in work/t70. First build exposed stale message references, focus API spelling and Kotlin heap exhaustion. Registered messages and true cognates, used the Android setter and rebuilt in-process with a 4 GiB Gradle heap.

- Initial emulator screenshots home, edit, grid, owl, blue, saved, rename, new and profiles show Home changing to Sam with an owl on cobalt. Corrected initial text selection and centered the grid after inspection.
- cargo fmt --all -- --check, strict workspace Clippy and cargo test --workspace passed (rust-final.log), pnpm test, typecheck, format:check, bin/doc-links check and git diff --check passed. pnpm lint returned 2 for 175 previous findings in five unchanged scripts under .claude/skills (lint.log).

### Validation 2026-12-12 · Codex · attempt 1 · FAIL

Independent validator on 2666c67 plus diff verified storage, restart and build. replacement.png showed SamAlex instead of Alex after keyboard launch. Recheck after focus correction.

### 2026-12-12 · Attempt 2 · Codex orchestrator

Select the existing text once the dialog has window focus and identify the field as a person name. Rebuild with the same Gradle flags and verify by typing Alex over Sam after IME launch.

The IME still collapsed selection (typed2.png). Use the existing name as the empty field hint instead. This keeps it visible and guarantees immediate replacement across keyboards without guessing IME timing.

### Validation 2026-12-12 · fresh Codex · attempt 2 · PASS

- Verified hint.png to alex.png replaced Sam with Alex. alex-picker.png and alex-home.png retained the cobalt owl across restart. final-grid.png shows 24 emoji. Verified the active-ID guard, localization and hint removal. No open review findings after correcting replacement and focus (forms, accessibility, tokens, UI state, assets, navigation, i18n, Rust and data reviews).
- gradle -Dorg.gradle.jvmargs=-Xmx4g -Pkotlin.compiler.execution.strategy=in-process --max-workers=4 -p apps/tv assembleDebug assembleHousehold testDebugUnitTest lintDebug passed in verified-build.log. Matching signing certificates, install -r succeeded and apk.sha matched device.sha. HDMI shield, shield-home, shield-edit, shield-grid and shield-return show the picker, name, clock, colors and all emoji. Household preferences left intact. Accepted fde71af and 54116e6.
- Combined Rust cleanup for T-070 and T-071 confirmed private target and build paths. Debug 17978392 KiB, below threshold. Kept warm.
