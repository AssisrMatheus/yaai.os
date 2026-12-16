# T-138 TV overlay fades and 0.1.10

- Goal: G1
- Agent: main Codex
- Attempts: 1/3
- Depends on: T-137

## Done when

- [ ] Fade the clock and details out, move while invisible and fade to 90% during the image dissolve. Reduced motion changes instantly.
- [ ] Only attribution shrinks to 13sp. Keep credits paired with the correct frame.
- [ ] Pass Gradle tests and emulator checks, push to main and wait for CI before release and Shield verification.

## Attempt log

2026-12-16 Main Codex. Scope covers TV screensaver and release only. Owner requested a fade, 90% opacity and smaller credits after 0.1.9 was published. Evidence in work/t138.

Self-review BP-STATE-013, BP-UI-016, BP-TOKEN-028, BP-MOTION-010/013, BP-A11Y-018, BP-NAV-012, BP-TEST-019. The ambient dissolve has its own screen duration, separate from focus motion. No findings open. Gradle testDebugUnitTest assembleDebug assembleDebugAndroidTest lintDebug passed. Emulator DialogueCheck screensaver passed at 90% and 13sp with motion off. Regular Preview, from Home Right six, OK, Down ten, OK, Down twice and OK. work/t138/timeline.jpg and bottom.jpg show the outgoing credit disappear and the clock and next credit fade in at opposite lower corners. Back restored Preview now. Emulator stopped. Clean copy passed pnpm lint, format:check and typecheck. bin/lint apps/tv and bin/doc-links check passed.

Independent validation PASS, Claude Opus 5.5, 2026-12-16. Verified the 4 s fade, 90% opacity and smaller credit, cancellation, instant reduced motion and emulator evidence. The animated path uses capture evidence.
