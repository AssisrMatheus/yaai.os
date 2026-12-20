---
description: Run the pull request and main checks, reproduce their selection and maintain test timings.
tags: [repo, ci, testing]
---

# Continuous integration

Every pull request and push to main starts four independent jobs on Ubuntu. New runs cancel superseded runs for the same pull request or branch. The owner requires the single check `CI passed` on main. It succeeds only when every job succeeds ([[best-practices/ci.rules]], [[invariants/ci.invariants]]).

| Job       | Local command after a frozen install                                                         |
| --------- | -------------------------------------------------------------------------------------------- |
| Lint      | `bin/lint && bin/doc-links check && pnpm format:check && actionlint .github/workflows/*.yml` |
| Typecheck | `pnpm exec turbo run typecheck --continue && pnpm exec tsc --noEmit`                         |
| Build     | `pnpm exec turbo run build --continue`                                                       |
| Test      | `bash .github/ci/test.sh 1 2`, then repeat with shard 2                                      |

Use the Rust toolchain in `rust-toolchain.toml`, Node from `.nvmrc`, pnpm from `packageManager` and Bun 1.4.3. Install with `pnpm install --frozen-lockfile`. Lint also needs cargo-deny 0.20.2, cargo-machete 0.9.2 and actionlint 1.7.12. Lint checks the whole repository, including docs on every change. Root TypeScript checking always runs.

## Linux renderer prerequisites

The build job also prepares [[tooling/playback-runtime.tool]]. Read Bun from the root `.bun-version` so the packager and CI use the same executable version. Ubuntu 26.04 ships mpv 0.41.0. For the headless build, verify source archives by SHA-256 and build libplacebo 7.387.0 and mpv 0.42.0 with ALSA and the libmpv OpenGL interface. Include the Vulkan headers for libplacebo’s stub functions and LuaJIT for mpv. Install patchelf for library relocation. Only the build job needs these dependencies.

The shared Ubuntu setup checks for Fontconfig, FreeType, XCB, xkbcommon and xkbcommon-x11 using `pkg-config`. When any are missing, it installs `pkg-config`, `libfontconfig-dev` and `libxkbcommon-x11-dev`, then repeats the check. The latter two packages pull in the FreeType, XCB and xkbcommon development files on Ubuntu 24.04. [Fontconfig package dependencies](https://packages.ubuntu.com/noble/libfontconfig-dev), [xkbcommon X11 package dependencies](https://packages.ubuntu.com/noble/libxkbcommon-x11-dev).

On 2026-12-01 the published 0.3.14 platform archive forwarded the X11 and Wayland features to its Linux crate. The Linux crate enables the Wayland backend’s dynamic loading feature. **Inference.** Compiling this graph requires no Wayland development package. The sharded tests run the benchmark CLI’s Cargo correctness tests. Live presentation measurements require a separate compositor session as described in [[tooling/ui-bench.tool]]. [Platform manifest](https://docs.rs/crate/gpui-pre-platform/0.3.14/source/Cargo.toml), [Linux manifest](https://docs.rs/crate/gpui-pre-linux/0.3.14/source/Cargo.toml).

## Renderer lab

The measured Linux workstation can also run the real product regression through `YAAI_RENDER_LAB=1 pnpm test`. After the deterministic tests finish, the test command builds the release Linux app, starts an isolated compositor per resolution and writes screenshots, traces and JSON reports under a fresh `target/renderer-lab-*` directory. Leave the variable unset for the ordinary test run.

Provision an isolated self-hosted Linux x64 runner matching the recorded CPU, GPU, graphics driver and compositor of [[research/sample-library-performance]]. Install Git, Cargo, the project's renderer build prerequisites, jq, and the Fakeland CLI built at `e374fc0ad1190f081cddf498bbe8fe96fdb94902` on its PATH. Set the repository Actions variable `YAAI_RENDER_LAB_RUNNER` to a label unique to that runner **after it is online**. Clear it when retiring the runner. A separate workflow runs the suite on pushes to main. With the variable unset the job skips before runner allocation. The lab never executes pull-request code. Its longer measurements have their own result alongside the required hosted checks. An offline configured runner can delay the optional lab result.

Each of the four measured workstation sizes gets 24 focus moves and 24 scrolls at the recorded two-millisecond dispatch phase. The gate requires p95 within 16.667 ms, zero eligible misses and at most 27 instrumented elements at 480p or 37 on the larger outputs. It verifies the reported CPU, GPU, driver and renderer against the measured machine before accepting the report. A different machine needs a separate measured baseline. The lab retries an invalid compositor measurement up to twice, keeping each attempt. A valid over-budget result fails immediately for that size. CI retains raw evidence for seven days on success and failure. See [[tooling/ui-bench.tool]] for trace semantics and the time limits in [[invariants/ci.invariants]] for hosted checks.

## Affected tests

For a PR, check out its head with full history and export `TURBO_SCM_BASE` and `TURBO_SCM_HEAD` as the base and head commit IDs. Append `--affected` to the workspace commands. The test script asks Turbo for the dry-run test graph using the same filter. A changed workspace and every workspace depending on it can contribute a test script. Mirror Rust path dependencies in workspace manifests. Knip ignores each Cargo-consumed mirror only in the workspace that declares it. Shared root configuration and CI definitions are global inputs. Root hook tests run for hook sources, runtime hook configs, the agent picker and shared root configuration. A docs-only edit runs the docs check without workspace or hook tests. Push jobs omit affected filtering.

## Timing and caching

Bun schedules one adapter file per Cargo test target (including doctests) or Bun test file in a selected workspace. A workspace with a custom test script runs that script as one unit. The root hooks have a separate file. Bun 1.4.3 partitions contiguous path ranges, and nextest offers slice or hash partitioning. [[tooling/test-shard.tool]] assigns these files longest first to the lightest of two shards and uses the median recorded duration for an unseen file. Measurements include starting the workspace test command. The aggregate compares timing snapshot digests so different inputs to the two selectors fail the check. The committed seed in `.github/ci/timings.json` comes from a full local run. The aggregate combines `shard-*.json` from a successful main push into the 90-day `main-timings` artifact. Both shards look up the last successful main push completed before their workflow started. They use the seed when the artifact is absent or expired. Only main publishes timing updates. Increase the matrix, shard count and digest outputs together when recorded test execution dominates setup and a trial lowers the slowest job time. Split a dominating suite into finer units first. This small suite cannot establish scaling efficiency or hosted latency.

The setup action restores the pnpm store, Cargo registry, Git dependencies, target and local Turbo cache. Cargo and Turbo share a cache key per OS, architecture, job, lockfiles, Rust toolchain and commit, with a fallback under the same dependency key. Turbo runs in local-only mode. To reproduce the full run, unset both SCM variables. To benchmark without task or compilation hits, use an isolated checkout with empty target and Turbo directories.

## Initial measurements

Local Linux command wall time in seconds, one run per condition. Each job started in a separate checkout with dependencies already installed. Cold runs had empty Cargo target and Turbo caches. Warm runs repeated the same commands. These measurements exclude runner provisioning, package downloads and artifact transfers.

| Job          |  Cold | Warm |
| ------------ | ----: | ---: |
| Lint         | 16.58 | 2.07 |
| Typecheck    |  0.84 | 0.79 |
| Build        | 20.04 | 0.06 |
| Test shard 1 |  7.80 | 5.26 |
| Test shard 2 | 15.55 | 1.25 |

The initial 12-second warm budget allows a little over twice the slowest measured job. The docs-only comparison from `c287bd1` to `a3cd160` selected zero test units in a clean checkout. The slower selector took 0.061 seconds, saving 5.20 seconds on the warm test critical path. Lint still validates the edited docs.

## Add a job

Declare the job beside the existing jobs, give it read-only permissions, pin each action SHA with its release in a comment and add its result to the aggregate. Check the workflow with actionlint and measure the cold and warm commands before raising the budget.

## TV releases

Add a changeset for `@yaai/tv` with `pnpm changeset`. Run `bin/tv-release --publish` from clean main on the signing machine. Follow [[tooling/tv-release.tool]]. GitHub Actions still runs normal checks but does no TV release work. Reuse the local Gradle daemon, build cache, Android SDK and incremental Cargo outputs. Run Android tests and assemble the release for both ARM targets in one Gradle invocation. Never publish the household build. The version code is major × 1,000,000 + minor × 1,000 + patch. Each lower component fits three digits. Keep the signing identity across upgrades.

Commit the Changesets version and changelog locally. Verify the signer and both ABIs before pushing main and publishing `yaai-tv.apk` with the changelog entry to the configured upstream repository regardless of visibility. Verify the uploaded digest. If interrupted after the version commit, retry from that commit with `bin/tv-release --resume`. Never overwrite a published version.

Keep a fine-grained Contents read token for this repository in private, backup-excluded device storage. Provision through the Android shell or [[screens/tv-settings.screen#Behaviours]]. Use a separate read-only token per device for QR setup. Validate the private release before saving a replacement. Never include credentials in QR codes, logs or the APK. Fetch metadata and the asset from the GitHub API over HTTPS. Follow a signed release asset redirect without credentials. Require the published SHA-256 digest and bound the APK to 128 MiB.

## Covers

- `apps/tv/src/update.rs`
- `apps/tv/src/main/kotlin/os/yaai/tv/UpdateToken.kt`
- `apps/tv/build.gradle.kts`
- `.changeset/config.json`

- `.github/`
- `Cargo.toml`
- `package.json`
- `tsconfig.json`
- `turbo.json`
- `tooling/lint/package.json`

## References

- https://docs.github.com/en/actions/reference/workflows-and-actions/workflow-syntax
- https://turborepo.dev/docs/reference/run#--affected
- https://github.com/oven-sh/bun/blob/bun-v1.4.3/src/runtime/cli/test/Timings.rs
- https://nexte.st/docs/ci-features/partitioning/
