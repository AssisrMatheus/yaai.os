# T-120 Vision setup backdrop

- Goal: G3
- Agent: main Codex
- Oracle: gradle -p apps/tv testDebugUnitTest assembleDebug assembleDebugAndroidTest, emulator captures and D-pad checks.
- Attempts: 1/3
- Depends on: T-119
- Children: none

## Objective

Use Mobbin streaming references to make first run feel like a media player.

## Done when

- Home, Videos, Library and Live use a left-aligned feature over original artwork with readable controls.
- Directional input and Back still work. Leaving setup removes the backdrop.

## Attempt log

2026-12-14 main Codex GPT-6.3 attempt 1. Reviewed streaming home and watchlist references via Mobbin. Use Vision’s feature layout with a local illustration. Scope TV presentation and docs. See work/t120.

Gradle build and unit tests passed. See work/t120/build.log, instrument.log and *-final.png. Home Down, OK opens Videos and Back restores YouTube. From navbar select Library, Live and Apps in turn. Apps clears the image. French and Portuguese Home captures fr-CA.png and pt-BR.png. Rechecked BP-ASSET-010, BP-ASSET-014, BP-STATE-020, BP-NAV-012 and BP-A11Y-013. Corrected inherited horizontal margin and avoided rebuilding the disconnected page for identical late results.

2026-12-14 independent Codex Astra PASS on staged diff, captures and instrumentation logs. Landed a540fd4. Cargo metadata private, debug 19,161,440 KiB retained. Emulator reused for Settings.
