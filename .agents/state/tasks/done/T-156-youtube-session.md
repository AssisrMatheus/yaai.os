# T-156: Runtime YouTube registration and account recovery

- Goal: G1
- Agent: Codex main
- Oracle: Gradle testDebugUnitTest assembleRelease, cargo test -p yaai-tv, APK inspection
- Attempts: 1/3
- Depends on: T-155
- Children: none

## Objective

Use the authorized device flow with private runtime settings and recover signed reads after authorization expiry.

## Done when

- [x] Managed credentials work without a bundled file. Reject partial configuration.
- [x] Retry discussion and playlist confirmation reads once after refresh, never a write.

## Notes / evidence

TV account bridge, Kotlin registration, tests, docs and changeset. No live account changes.

## Questions

Unmanaged devices still need an authorized registration source.

## Attempt log

2026-12-19 Codex Astra attempt 1. Follow the YouTube source spec and preserve the existing viewer and client grant keys.

From 5a3830d, Gradle -p apps/tv --build-cache -PtvPublication=true testDebugUnitTest assembleRelease passed, including both new registration tests. Cargo test -p yaai-tv -p yaai-youtube-source passed 297, one ignored. Scoped Clippy with -D warnings and cargo fmt passed. Evidence in work/t156. No live managed TV or Google requests. Awaiting Claude review.

2026-12-19 PASS Claude Opus 5.5 attempt 1 against 5a3830d. Verified managed policy priority, read allowlist, retained confirmation and absence of registration in the release APK. Policy keys require direct device policy configuration. Worker clears its byte copy, strings live for the activity. Review BP-SEC-002, BP-CONF-004/009, BP-RUST-048/064, BP-TEST-007. No open findings. Private debug 20,506,088 KiB retained.
