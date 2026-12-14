# T-121 Connected services

- Goal: G3
- Agent: main Codex
- Oracle: cargo test -p yaai-tv, Gradle unit and debug assembly, Android TV emulator Settings with empty services and a disposable offline TV fixture.
- Attempts: 1/3
- Depends on: T-119
- Children: none

## Objective

Manage all viewer connections in Settings including Live TV.

## Done when

- Show saved status and relevant connection and disconnection actions. Reuse existing pairing flows.
- Add, edit, replace or delete the viewer’s TV source. Keep failed changes from replacing saved data. Confirm deletion, invalidate outstanding work and clear dependent TV state.
- No credential disclosure. Check focus, cancellation, persistence and docs.

## Attempt log

2026-12-14 main Codex GPT-6.3 attempt 1. Scope TV host, existing profile grant reads, source session, messages, docs and tests. Evidence in work/t121.

### Validation 2026-12-14, Codex GPT-6.3 Astra, attempt 1, PASS

Fresh reviewer checked staged changes against ccb2287. Evidence under work/t121 includes build.log, checks.log, instrument.log, connected.png, actions.png, verification.log and http.log. Emulator exercised an offline M3U fixture via a loopback server, app restart, failed edit with saved data intact, valid edit, replace, cancellation, confirmed deletion and absent source file. Cancel had default focus. Rust covered late replies, credentials and isolation. After validation a final SettingsPage focus guard blocked background Home focus requests. Rebuilt and repeated Jellyfin Connect, cancel, OK, Live TV Add source, cancel and Back to Home, browse and streams. No account enrollment or physical device tests.

### Code review

Changes review for a213f31. cargo test -p yaai-tv -p yaai-i18n passed (156 passed, one ignored), scoped Clippy with warnings denied, workspace rustfmt check, Gradle testDebugUnitTest assembleDebug assembleDebugAndroidTest, Android x86_64 build, browse and streams instrumentation, pnpm format:check, git diff --cached --check and bin/doc-links check exited 0. Staged lint clean. pnpm lint exited 2 with 175 findings only in unchanged .claude/skills/emil-fix-layout-shift and emil-package-my-work scripts, see lint-final.log.

- BP-NAV-001, confidence 100, fixed. ViewerSettings.kt routed Twitch Open through twitch(disconnect), starting pairing. Dispatch the selected action and open Live directly.
- BP-NAV-012, confidence 100, fixed. HomeActivity.kt called enterHome() while the service list was showing, allowing background views to take focus. Refresh only Home stations for TV changes and block Home descendant focus while Settings is visible.
- BP-DATA-006, BP-SEC-020, BP-NAV-013, BP-TEST-006 checked. Existing owner-filtered grants only, status projected without credentials, one private TV file per viewer. No schema change. Two findings fixed, zero open.

Private Cargo target confirmed by metadata. Debug 20,488,652 KiB retained under the cleanup threshold. Fixture removed, server and emulator stopped.
