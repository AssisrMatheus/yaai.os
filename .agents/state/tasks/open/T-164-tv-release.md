# T-164 Publish TV 0.4.0

- Owner Codex main. Attempts 1/3. No children.
- Objective: push main and publish the standard signed TV release requested by the owner.
- Oracle: bin/tv-release --publish, remote main and tag at the release commit, GitHub asset matches local SHA-256. Confirm both ARM ABIs and no household registration.
- Scope: release metadata and records only. T-163 projector installation remains separate.

## Attempt log

2026-12-21 Codex main attempt 1. Upstream main dd4ec3c6, latest release tv-v0.3.1. Include T-161 subscription shelves as a minor change and T-162/T-163 sleep fixes as a patch. Use docs/tooling/tv-release.tool.md and docs/repo/ci.md. Evidence in work/t164.
