# T-132 TV Dusk

- Agent: main session, attempt 1. No dependencies or children.
- Scope: TV rotation, shader, tests, TV messages and screen docs. Base 2e8128a0.
- Goal: Mix fresh Dusk scenes with NASA in the shared TV backdrop and saver. Preserve overlays and reduced motion.
- Oracle: Gradle testDebugUnitTest and assembleDebug pass, GLSL compiles, emulator shows Dusk under existing UI. Check independent draws, all requested ranges and slow bend and whirl, plus active viewer primary colour.

## Attempt log

Started 2026-12-16.

- Validation assigned to Claude Opus 5.5 medium, job 600e606e-b930-4a96-9832-26cd50f555bf, read-only.

2026-12-16 Main implemented 26277744 and a349a0a9. The picker follows hover and focus without selecting a viewer or changing the seed. The single Dunes preset always uses the 40 ceiling. Local OpenGL ES 3 fragment port of the inspector evaluates film in place. The original Mac process and native example are untouched.

Gradle testDebugUnitTest assembleDebug assembleDebugAndroidTest lintDebug passed. glslangValidator apps/tv/src/main/res/raw/dusk.frag, bin/lint apps/tv, bin/doc-links check, scoped oxfmt and pnpm tests for TV and i18n passed. See work/t132. Emulator DialogueCheck screensaver passed for media, dismissal and synthetic two-profile mouse hover and focus. From Home, Right six times and OK, Down ten times and OK, Down twice and OK opened Preview. Back returned to Preview now. Home and Settings, NASA and Dusk, picker, clock and reduced motion visible in home, menu2, previewmenu, picker2, preview, rotation and still5–7 PNGs. With 1.3 font scale and disabled animation still6 and still7 were byte-identical. Restored both settings and stopped the emulator. No Shield check.

Self-review covered BP-UI-016, BP-STATE-013/020, BP-TOKEN-029, BP-MOTION-010/013, BP-A11Y-018, BP-NAV-012, BP-ASSET-014, BP-PERF-015, BP-I18N-001 and BP-TEST-019. Addressed software GPU stalls by reducing only Dusk resolution after sustained slow frames. Guarded hover exit against late events from the previous target. No controls or form changes. Private target/debug measured 20710700 KiB, below cleanup threshold.

2026-12-16 Independent validation PASS. Claude Opus 5.5 confirmed the build, unit results, GLSL, screen behaviour and captures. Main ran the picker check in DialogueCheck and observed screensaver=passed in work/t132/device.log. Accepted.
