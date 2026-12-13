# Vision YouTube comments

Follow-up to 2026-12-12-vision-shield.md. T-051 and T-003 remain open. Commits 8249754 and 97d75cc add emoji support, compact comment threads and lateral voting. Shield was playing a show and remains on f6ebb0f.

## Verification

The Android TV 36 emulator ran the debug comments specimen at 100 and 110 percent using an isolated debug APK copy without ARM libraries. See work/vision/comm7.png through comm11.png and comm15.png through comm21.png. Verified emoji-only content, focus, reply expansion, collapse, touch, lateral thumb movement and a local vote. No account writes. Real custom artwork and household playback with these changes still need device verification.

## Code review

Changes reviewed against Rust, ownership, errors, module design, tests, services, UI, state and accessibility rules. BP-A11Y-003 and BP-UI-021 surfaced two input failures. List item callbacks missed remote OK and pointer activation with the nested thumb. Explicit key handling and a separate clickable thread container fixed both. Retested, zero open findings in changed code.

Cargo format, workspace Clippy with warnings denied, workspace tests, pnpm format check, typecheck, tests, doc links and staged lint passed. Android unit tests (112), lintDebug and both builds passed in work/vision/integration86.log. Workspace pnpm lint exits 2 with 175 unrelated findings in .claude/skills/emil-fix-layout-shift and emil-package-my-work. Rust debug artifacts below cleanup threshold.

## Chat emoji and comment placement

684848e adds live Unicode PNG support with a restricted static path and shared comment fallbacks. The playback Comments panel uses the chat placement control on the right. Shield remains unchanged. Verified a public heart PNG from MediaServiceCore's live chat fixture and ran 124 provider tests and 113 Android tests. No live account session used. Android TV emulator captures under work/vision include comm89 for the tooltip, comm97 for Down returning to the message, and comm100 through comm105 for retained replies through both modes and Back restoring the parent.

Changes review and independent check found two BP-A11Y-003 cases. Down focused an inner Like button and Back from placement left focus there after collapse. Blocking descendant focus for remote navigation and requesting list focus before collapse fixed both. No open findings. Workspace Rust tests, format, Clippy, pnpm format check, typecheck, tests, doc links and Android builds and lint passed. The same 175 unrelated workspace lint findings remain. See integration89.log and live87 logs.
