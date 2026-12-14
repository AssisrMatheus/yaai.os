# T-119 Vision first run

- Goal: G3
- Agent: main Codex
- Oracle: gradle -p apps/tv testDebugUnitTest assembleDebug and inspect unconfigured Android TV Home, Library, Videos and Live with D-pad and Back.
- Attempts: 1/3
- Depends on: none
- Children: none

## Objective

Give disconnected viewers quiet Vision setup states and clear service actions.

## Done when

- First run offers services instead of retry for missing configuration. Real failures retain recovery.
- Home, Library, Videos and Live show a localized explanation and reachable actions with visible focus. No automatic pairing.
- Android checks and doc links pass.

## Notes / evidence

TV presentation, account state mapping, TV messages and screen docs only. Keep credentials, playback and configured content intact. Captures under work/t119.

## Attempt log

2026-12-14 main Codex GPT-6.3 attempt 1. Reproduced false YouTube failure, repeated modal prompt and sparse disconnected pages. Use shared Vision presentation and existing action routes.

Build passed with gradle -p apps/tv testDebugUnitTest assembleDebug assembleDebugAndroidTest and x86_64 debug repack per docs/repo/android-tv-testing.md. Browse and streams instrumentation passed. See work/t119/build.log, checks.log, fresh.png, home.png, library1.png, libfocus.png, videos.png, return.png, live-final.png, live-back.png, fr.png, pt.png and tree.xml. From Home, Down, OK and Back restored YouTube. Right then OK opened Library, Right and Back restored sidebar. From Home, Right three times, OK then Right and Back restored Live navigation. Fixed late Home focus restoration (BP-NAV-012), shortened repeated copy (BP-UI-030), checked localized labels (BP-I18N-001). No physical TV or account enrollment.

The test launch with -read-only -wipe-data reset the shared emulator before its temporary session began. Prior profile and TV setup lost. No accessible backup found. Reinstalled updated debug app. Added disposable AVD guidance and integrated AI for UI and Stop Slop in 5c562fe.

### Validation 2026-12-14 Codex Astra attempt 1 PASS

Fresh reviewer checked staged TV changes against 5c562fe and work/t119 captures and logs. No blocking findings. Main then guarded inline notices and cleared stale media on sign-in. Rebuilt, repeated browse and streams checks and verified Videos, missing registration and Back in yt-final.png, missing.png and after-back.png. Mouse activation worked, cursor shape unverified. b1750d5 accepted. Cargo metadata confirmed private target, debug 19,161,440 KiB retained.
