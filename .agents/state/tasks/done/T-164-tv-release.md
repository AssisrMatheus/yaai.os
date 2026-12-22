# T-164 Publish TV 0.4.0

- Owner Codex main. Attempts 1/3. No children.
- Objective: push main and publish the standard signed TV release requested by the owner.
- Oracle: bin/tv-release --publish, remote main and tag at the release commit, GitHub asset matches local SHA-256. Confirm both ARM ABIs and no household registration.
- Scope: release metadata and records only. T-163 projector installation remains separate.

## Attempt log

2026-12-21 Codex main attempt 1. Upstream main dd4ec3c6, latest release tv-v0.3.1. Include T-161 subscription shelves as a minor change and T-162/T-163 sleep fixes as a patch. Use docs/tooling/tv-release.tool.md and docs/repo/ci.md. Evidence in work/t164.

2026-12-21 Codex main. df78cb87 added two changesets. bin/tv-release --publish --json created 83ccb380, tested, signed, pushed main and published tv-v0.4.0 as latest. Both remote refs agreed at publication. GitHub download and local release match byte for byte. See work/t164/publication.log, refs, release.json, signer.log, abis.log and hash. Five release tool tests, TV lint, formatting, doc links and diff checks passed. Scoped release review found no issues.

### Validation 2026-12-21 Codex Astra attempt 1 PASS

Independent validation of 89a4e6a6..83ccb380 confirmed main and tag, release notes, version 0.4.0 (4000), pinned signer, ARM64 and ARMv7, no private registration, downloaded APK identical to local, digest ed239d84df5378afb4ae22b3b541f6052c24d6eee115f7716696fe0401c809d9. Accepted. Retained local target/debug at 20263924 KiB below cleanup threshold.
