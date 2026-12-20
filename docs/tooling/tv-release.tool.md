---
description: Build the signed universal TV APK locally and publish a verified Changesets release.
tags: [tooling, tv, release]
---

# TV release

## Synopsis

```sh
bin/tv-release
bin/tv-release --publish
bin/tv-release --resume
```

## Commands

The default builds and signs the current package locally without changing Git or contacting GitHub. Use the installed SDK and Gradle 9.4.1 via the local signing configuration described in the tool README. Run Android tests and assembleRelease together with the Gradle cache enabled. Verify the pinned signing certificate and ARMv7 and ARM64 libraries.

## Options

- `--publish` requires clean main, the configured upstream repository (public or private) and a TV-only Changesets plan. Commit the version locally, build, then push that exact commit to main without force. Publish the stable version tag with the matching changelog entry and verify the uploaded digest per [[repo/ci#TV releases]].
- `--resume` retries from a clean matching release commit without applying a second bump. Existing tags are never overwritten.
- `--json` emits one machine-readable result.
- `--help` shows usage without building an APK.

## Exit codes

- 0 for a verified build or publication.
- 2 for invalid input or a failed precondition.
- 1 for a failed dependency or I/O error.

## Output

Plain verdict or JSON with success, tag, APK path and release URL on success, or success and error on failure. Diagnostics go to stderr. Local artifacts stay under ignored `work/tv-release/`.

## Covers

- `bin/tv-release`
- `tooling/tv-release/`
