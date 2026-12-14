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

### Validation 2026-12-14, Codex, attempt 1, PASS

Independent reviewer verified c5f46f8..78fc6fc, release metadata, private stable status, tag and pushed main, signer, ARMv7 and ARM64 and version 0.1.5 (1005). Publisher tests passed. GitHub and local APK SHA-256 both b2897f630781bd938d9fd4bbdfff2475e2622bd65f88f9a91ea527339ae74ab6. See work/t122/publish.json and results. No device upgrade. Git diff, staged lint and documentation checks passed. Private Cargo debug output 20,488,652 KiB retained below threshold.
