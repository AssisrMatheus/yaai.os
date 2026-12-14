---
description: Run the pull request and main checks, reproduce their selection and maintain test timings.
tags: [repo, ci, testing, old]
superseded_by: '[[repo/ci#TV releases]]'
commit: pending
---

## TV releases

Add a changeset for `@yaai/tv` with `pnpm changeset`. A separate main workflow provisions Java 17 and the Android SDK, runs the Changesets CLI, builds both ARM targets in one release APK and signs it with the configured release key. Hosted builds compile Kotlin in the Gradle process with a 3 GiB heap and a single Gradle worker to avoid running both compiler variants concurrently. It publishes a stable `tv-vMAJOR.MINOR.PATCH` GitHub release containing `yaai-tv.apk` and the TV changelog entry. Never publish the household build. The package version sets the Android version code as major × 1,000,000 + minor × 1,000 + patch. Each lower component fits three digits. Keep the signing identity across upgrades.

Configure Actions secrets `TV_KEYSTORE` (base64), `TV_KEYSTORE_PASSWORD` (same key and store password) and `TV_TWITCH_CLIENT_ID` (public registration). Only main can release. The bot pushes the version commit before creating the release. If publication fails after the push, rerun the job on its original revision and verify the existing version commit before publishing.
