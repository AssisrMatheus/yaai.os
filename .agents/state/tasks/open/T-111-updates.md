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

- [ ] Conditional update icon after Settings downloads newer GitHub APK and opens installer, Changesets Actions release build
- [ ] Applicable regression checks and docs are current

## Notes / evidence

- Write scope and exclusions: TV updates and release automation only.
- Governing references: docs/repo/ci.md and docs/screens/tv-home.screen.md.
- Evidence and artifact locations: work/releases.

## Questions

2026-12-13 owner chose private releases, device-local read access and existing Shield key in Actions secrets.

## Attempt log

2026-12-13 Codex implementation 1. Changesets CLI trial produced 0.1.1. Fresh Android tests, household and release builds passed (seven.log), scoped Clippy and 282 Rust tests passed (one ignored). Shield certificate matched and the installed build hides the icon without a token. Independent review found that a release retry could reject an existing version commit. Recovery now verifies parent and tree before reusing it. Live private release check pending.

Hosted run 49125100015 versioned successfully but sdkmanager was absent. Explicitly install Temurin 17 and Android SDK tools before requesting API 36 and NDK 27.2.
