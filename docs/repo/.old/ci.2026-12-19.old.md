---
description: Run the pull request and main checks, reproduce their selection and maintain test timings.
tags: [repo, ci, testing, old]
superseded_by: '[[repo/ci#TV releases]]'
commit: 2eee407
---

## TV releases

Commit the Changesets version and changelog locally. Verify the signer and both ABIs before pushing main and publishing `yaai-tv.apk` with the changelog entry to the private repository. Verify the uploaded digest. If interrupted after the version commit, retry from that commit with `bin/tv-release --resume`. Never overwrite a published version.
