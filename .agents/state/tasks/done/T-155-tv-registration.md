# T-155: Public TV registration boundary

- Goal: G1
- Agent: Codex main
- Oracle: assembleRelease with local registration, inspect APK, reject a dummy asset and verify household packaging
- Attempts: 1/3
- Depends on: none
- Children: none

## Objective

Check SmartTube and keep the household YouTube client out of public APKs.

## Done when

- [x] Release omits the asset and rejects reintroduction. Household still includes it when configured.
- [x] Document how SmartTube obtains its client and what public sign-in requires.

## Notes / evidence

TV build, docs and changeset only. Follow the YouTube source spec and ADR 0023. No published artifacts or credentials changed.

## Questions

Owner requested SmartTube’s connection and data flow. Public sign-in still lacks an authorized registration source.

## Attempt log

2026-12-19 Codex main, Astra. Compare MediaServiceCore with the active Gradle source sets and test assembled APKs.

After setting ANDROID_HOME to the signing SDK, Gradle --build-cache -PtvPublication=true testDebugUnitTest assembleRelease passed. Plain assembleHousehold assembleRelease produced one household asset and zero release assets. A dummy empty JSON object in src/release/assets/tv-client.json caused assembleRelease to fail with the registration warning. Removed fixture, rebuilt successfully. Logs in work/t155. Pending independent Antigravity review.

2026-12-19 PASS Antigravity Opus 5.5 attempt 1 vs 01f90578. Independently checked both variants, debug, negative and clean builds and vendor citations. Guard covers the release APK only. Reran format after correcting changeset quoting, passed. Workspace lint still fails in unrelated Emil scripts. pnpm test, typecheck (no tasks), bin/doc-links check and diff check passed. BP-SEC-002 fixed at source sets and verified in APK. Private debug 20,450,336 KiB retained.
