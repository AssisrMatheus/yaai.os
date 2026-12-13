# Vision playback and collections

No owner action required. T-003 and T-051 continue. See previous 2026-12-12-vision-comments.md.

5552816 covers T-061 and T-064 navigation, focus, motion and artwork. e88129d covers T-062 layered transport and chat. dc353c3 covers T-063 scoped playback choices. No push. Household APK SHA-256 2017421e808c92c2eef224ec2adc6ae7825206a4d2b5c18a61733caa015eacff matched the installed Shield APK and rebuild. Signing certificates matched before replacement. No uninstall, data clearing or launcher changes. The system Home resolver returned ResolverActivity before and after. Started yaai.os explicitly. Left Jellyfin on the previously selected first show. No crash in the Shield log during testing. Playback may have updated provider history.

## Evidence

Emulator first. Built the x86_64 Android library and signed a separate debug copy for the TV 36 AVD. Temporary instrumentation in work/vision/t64/VisionFixture.kt exercised real navigation with local feed responses and simulated playback state. Removed that branch and stopped the emulator. The permanent scopes instrumentation passed using an isolated preferences file. Device work used 720p SDR Elgato stills after individual actions. See work/vision/t64 and each task log. First household install covered Plex subtitle restoration, recorded and live Back, chat placement, pause and More. Final update refined carousel residency and the YouTube heading slot. Retested those flows and Jellyfin grid movement. Provider metadata must identify a series or a single collection. Uncertain membership falls back to a single title. Cross-title matching was tested with fixtures.

## Checks and review

Cargo workspace tests, Clippy with warnings denied and rustfmt passed. pnpm format check, typecheck and tests passed. Workspace lint still fails on 175 unchanged findings in .claude/skills/emil-fix-layout-shift and emil-package-my-work. Staged lint and doc links passed. Gradle testDebugUnitTest (122), lintDebug (0 errors), debug, test and household APKs passed. Logs under work/vision/t64-*. Private target/debug measured 20135208 KiB below the cleanup threshold.

Changes review covered Rust ownership, async cancellation, errors, data boundaries, profile storage, UI, state, motion, navigation, accessibility and testing. No SQLite schema change. Fixed BP-NAV-012 focus loss, BP-MOTION-006 heading shift, BP-STATE-005 visible artwork eviction and BP-STATE-027 premature persistence. No unresolved code blockers. No running implementation agents or builds.
