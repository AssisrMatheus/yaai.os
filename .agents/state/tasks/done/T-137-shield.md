# T-137 TV 0.1.9 on Shield

- Goal: G1
- Agent: main Codex
- Attempts: 1/3
- Depends on: T-136
- Children: none

## Objective

Commit to main, test, push, release the signed TV update and install on Shield sif. The owner requested release to the existing upstream. GitHub is public. Compare the packaged registration byte for byte with the already published 0.1.8 APK before distribution.

## Done when

- [x] TV-only patch, local tests and signed universal release pass.
- [x] Main pushed, CI passes, public GitHub tag and APK match the verified build.
- [x] Shield updates in place, installed APK matches, launch and HDMI Preview checked.

## Attempt log

Preflight verified the Shield runs the same 0.1.8 digest as GitHub. Changesets plans only TV 0.1.9. Logs in work/t137.

2026-12-16 Main Codex. c56f0ab7 passed local checks and bin/tv-release --json. The signer, both ABIs and previously public registration match. Pushed main. GitHub Check 49856412060 passed both test shards, typecheck and lint. Native build failed E_BUN before release. The optional lab had no runner.

CI repair. Read the existing CI Bun 1.4.3 pin from the root version file and prepare mpv 0.42.0 with libplacebo 7.387.0 from checksum-verified sources on build runners. Ubuntu 26.04 offers 0.41.0 and 7.360.0. Local Meson builds and bin/playback-runtime release --json succeeded (mpv.log and runtime.log). BP-CI-006/019/020 and BP-DEPS-002 review. Pinned upstream build dependencies only, no application service calls. No change to the TV registration or release checks.

Codex independent CI review PASS. Both source digests and locally built versions confirmed. actionlint, clean pnpm lint, format:check and typecheck passed. Hosted verification pending.

Hosted build 49859651929 failed in libplacebo vulkan_stubs.c. The local machine had Vulkan headers and LuaJIT installed. Declare both build inputs explicitly. No check relaxed.

2026-12-16 Main Codex. All 35 workspace tests passed uncached. GitHub Check 49860154744 passed on 54e980ff including lint, build, typecheck and both shards. Optional Renderer lab skipped because its runner variable was unset. Final signed bin/tv-release --json output was identical to the previous verified build. Main, origin/main and tv-v0.1.9 matched 54e980ff on publication. Used GitHub CLI for the public release with the same already public TV registration as 0.1.8. SHA-256 8bdc20b1227de9f7615b5975c6c3038dc78b6462c143425e1c94e6639b5c23a3 matched the local APK, GitHub asset and Shield sif installed package. In-place update to versionCode 1009, cold launch OK. HDMI Guest, Settings, Screensaver, Preview now showed a Dusk scene with time at top right. Evidence in work/t137. Private target/debug 11937780 KiB retained.

Independent release validation PASS, Codex. Saved logs and digests agree. HDMI continued through top left, bottom left and bottom right, showing a two-line NASA credit opposite the clock. Back restored Preview now. Follow-up T-138 supersedes the initial overlay treatment.
