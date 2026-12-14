# T-122 Private TV release 0.1.5

- Goal: G3
- Agent: main Codex
- Oracle: bin/tv-release --publish, GitHub digest and remote tag equality
- Attempts: 1/3
- Depends on: T-121
- Children: none

## Objective

Publish the requested signed TV update to private GitHub.

## Done when

The TV version and release match, main is pushed and the uploaded APK matches the tested signed build.

## Attempt log

Attempt 1. Release metadata and tracking only. Follow docs/repo/ci.md and docs/tooling/tv-release.tool.md. Evidence under work/t122. No device installation.
