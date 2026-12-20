---
description: Build the signed universal TV APK locally and publish a verified Changesets release.
tags: [tooling, tv, release, old]
superseded_by: '[[tooling/tv-release.tool#Options]]'
commit: pending
---

## Options

- `--publish` requires clean main, the private upstream repository and a TV-only Changesets plan. Commit the version locally, build, then push that exact commit to main without force. Publish the stable version tag with the matching changelog entry and verify the uploaded digest per [[repo/ci#TV releases]].
