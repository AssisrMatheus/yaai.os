# T-111: Conditional update icon after Settings downloads newer GitHub APK and opens installer, Changesets Actions release build

- Goal: G3
- Agent: Codex T-111
- Oracle: Android unit tests and Shield inspection of Conditional update icon after Settings downloads newer GitHub APK and opens installer, Changesets Actions release build
- Attempts: 1/3
- Depends on: none
- Children: none

## Objective

Conditional update icon after Settings downloads newer GitHub APK and opens installer, Changesets Actions release build

## Done when

- [x] Conditional update icon after Settings downloads newer GitHub APK and opens installer, Changesets Actions release build
- [x] Applicable regression checks and docs are current

## Notes / evidence

- Write scope and exclusions: TV updates and release automation only.
- Governing references: docs/repo/ci.md and docs/screens/tv-home.screen.md.
- Evidence and artifact locations: work/releases.

## Questions

2026-12-13 owner chose private releases, device-local read access and existing Shield key in Actions secrets.

## Attempt log

2026-12-13 Codex implementation 1. Changesets CLI trial produced 0.1.1. Fresh Android tests, household and release builds passed (seven.log), scoped Clippy and 282 Rust tests passed (one ignored). Shield certificate matched and the installed build hides the icon without a token. Independent review found that a release retry could reject an existing version commit. Recovery now verifies parent and tree before reusing it. Live private release check pending.

Hosted run 49125100015 versioned successfully but sdkmanager was absent. Explicitly install Temurin 17 and Android SDK tools before requesting API 36 and NDK 27.2.

Combined cleanup for T-109 through T-111. Private target/debug measured 22,248,912 KiB. After cargo clean --profile dev --dry-run -v confirmed only disposable debug files, cargo clean --profile dev removed 23.3 GiB. Zero KiB remained before subsequent hooks. Release artifacts retained.

Owner requested future reuse on HY450 Max. Provisioned the Shield and verified private release API access from the owner-only environment file outside Git. Future projector setup is documented in the TV README.

Hosted run 49125361441 compiled Rust for both targets in 8m31s. Concurrent Kotlin builds exhausted the default heap. Serialize Gradle work with a 3 GiB in-process compiler on hosted runners.

Run 49126967244 passed versioning, testing, signing and publication. Changesets generated 4837d06 and tv-v0.1.1. On Shield, the private feed revealed Update to the right of Settings. After allowing installs for yaai.os, Android returned to profile selection. A second activation downloaded and staged the package and Install updated in place. Android reported version 1001. The installed APK SHA-256 matched the GitHub digest 4c0935a900117bf8c208cf8237be4f4ffb32150396c206021fadf06dca3801c2. The icon disappeared, the signed-in Videos feed remained available and the profile survived. See /tmp/yaai111-updatefocus.png, downloading, nativeinstall, installed and releasedvideos. No changeset remains. Hosted ShellCheck flagged unquoted braces in the retry branch. Quoted the revision and verified all workflows locally with ShellCheck and actionlint. Final warm debug outputs measured 1,729,548 KiB.

2026-12-13 fresh independent Codex review PASS for 9e6e9e4..4837d06 plus 80a5e22. Verified six Shield captures, download digest, CI results, documentation and local workflow checks.
