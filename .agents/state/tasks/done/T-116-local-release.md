# T-116: Local TV releases

- Goal: G3
- Agent: Codex main
- Oracle: bin/tv-release --publish creates tv-v0.1.2 with signed universal APK matching GitHub digest
- Attempts: 1/3
- Depends on: none
- Children: none

## Objective

Replace the hosted release job with a fast local Changesets release.

## Done when

- [x] Time warm runs, verify signing, both ABIs and remote release, retain ordinary CI.
- [x] Applicable regression checks and docs are current

## Notes / evidence

- Local TV release tool and CI docs. Normal checks and device installations unchanged.
- docs/repo/ci.md and docs/tooling/tv-release.tool.md
- work/t116/publish, warm4 and final checks. Signed work/tv-release/yaai-tv.apk.

## Questions

None.

## Attempt log

2026-12-13 attempt 1. Tool c36da61, release 55ba4dc. Warm 1.711 s, full publication 27.526 s. GitHub SHA-256 matches fb0b602e5382a34247561fbc8cb099eeb81469ca31ed82d579326877713ed248. Rust 676 passed and three ignored. Android tests, pnpm tests, typecheck, formatting, Clippy, scoped lint and docs passed. Fixed BP-DEPS-007 and BP-RUST-044. Full lint has 175 existing findings in linked Emil scripts. Debug output 20,635,232 KiB retained below threshold.

### Validation 2026-12-13, OpenAI GPT-6, attempt 1, PASS

Independent review of 1f8344b..55ba4dc and archive marker confirmed unchanged regular CI, documented commands and timings. apksigner verified the pinned Android Debug certificate. aapt confirmed 1002 and both ARM ABIs with libyaai_tv.so. The stable tag points at the release commit and the uploaded digest matches. Regression checks confirmed with the existing lint exception above. Accepted and closed.
