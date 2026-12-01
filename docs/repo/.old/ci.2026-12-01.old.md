---
description: Run the pull request and main checks, reproduce their selection and maintain test timings.
tags: [repo, ci, testing, old]
superseded_by: '[[repo/ci#Affected tests]]'
commit: pending
---

# Continuous integration: Affected tests

## Affected tests

For a PR, check out its head with full history and export `TURBO_SCM_BASE` and `TURBO_SCM_HEAD` as the base and head commit IDs. Append `--affected` to the workspace commands. The test script asks Turbo for the dry-run test graph using the same filter. A changed workspace and every workspace depending on it can contribute a test script. Mirror Rust path dependencies in workspace manifests. Knip ignores the lint runner’s mirrored dependency because Cargo consumes it. Shared root configuration and CI definitions are global inputs. Root hook tests run for hook sources, runtime hook configs, the agent picker and shared root configuration. A docs-only edit runs the docs check without workspace or hook tests. Push jobs omit affected filtering.
