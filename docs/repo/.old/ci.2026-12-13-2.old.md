---
description: Run the pull request and main checks, reproduce their selection and maintain test timings.
tags: [repo, ci, testing, old]
superseded_by: '[[repo/ci#TV releases]]'
commit: pending
---

## TV releases

Keep a fine-grained Contents read token for this repository in private, backup-excluded device storage. Only the Android shell may provision or clear it. The Shield and HY450 Max share the same read-only credential, provisioned separately after installation from an owner-only environment file outside the repository. Refresh both devices when rotating it. Fetch metadata and the asset from the GitHub API over HTTPS. Follow a signed release asset redirect without credentials. Require the published SHA-256 digest and bound the APK to 128 MiB.
