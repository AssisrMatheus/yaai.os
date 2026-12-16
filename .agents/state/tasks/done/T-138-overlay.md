# T-138 TV overlay fades and 0.1.10

- Goal: G1
- Agent: main Codex
- Attempts: 1/3
- Depends on: T-137

## Done when

- [x] Fade the clock and details out, move while invisible and fade to 90% during the image dissolve. Reduced motion changes instantly.
- [x] Only attribution shrinks to 13sp. Keep credits paired with the correct frame.
- [x] Pass Gradle tests and emulator checks, push to main and wait for CI before release and Shield verification.

## Attempt log

2026-12-16 Main Codex. Scope covers TV screensaver and release only. Owner requested a fade, 90% opacity and smaller credits after 0.1.9 was published. Evidence in work/t138.

Self-review BP-STATE-013, BP-UI-016, BP-TOKEN-028, BP-MOTION-010/013, BP-A11Y-018, BP-NAV-012, BP-TEST-019. The ambient dissolve has its own screen duration, separate from focus motion. No findings open. Gradle testDebugUnitTest assembleDebug assembleDebugAndroidTest lintDebug passed. Emulator DialogueCheck screensaver passed at 90% and 13sp with motion off. Regular Preview, from Home Right six, OK, Down ten, OK, Down twice and OK. work/t138/timeline.jpg and bottom.jpg show the outgoing credit disappear and the clock and next credit fade in at opposite lower corners. Back restored Preview now. Emulator stopped. Clean copy passed pnpm lint, format:check and typecheck. bin/lint apps/tv and bin/doc-links check passed.

Independent validation PASS, Claude Opus 5.5, 2026-12-16. Verified the 4 s fade, 90% opacity and smaller credit, cancellation, instant reduced motion and emulator evidence. The animated path uses capture evidence.

2026-12-16 Release dddd65f5. All 35 local tests passed uncached. The required GitHub Check 49864614962 passed lint, typecheck, build, both test shards and aggregate. GitHub CLI published the signed release APK with unchanged public registration from TV 0.1.9 after CI. Tag tv-v0.1.10 matched origin/main and HEAD. SHA-256 984e552cb930723d7c73d305682833063aa48c5cb3a4a242931dd6d3ee04a829 matched local, GitHub and installed Shield sif APK. In-place update, version 1010, cold start OK. HDMI picked Guest and opened Settings, Screensaver, Preview now. Private target/debug 12609196 KiB retained.

Independent release validation PASS, Codex, 2026-12-16. Signer, registration, both ARM libraries, CI and installed package verified. HDMI shieldfade.jpg shows the clock fade between corners. lower.png shows the smaller NASA credit. Back returned to Preview now. The capture tool logged a buffer warning on shutdown but the 14-second clip decoded successfully. Accepted.
