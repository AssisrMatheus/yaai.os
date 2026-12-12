# T-035: YouTube discovery metadata

- Goal: G3
- Agent: Codex
- Oracle: cargo test --offline -p yaai-youtube-source, cargo check --offline -p yaai-native, scoped Clippy
- Attempts: 1/3
- Depends on: none
- Children: none

## Objective

Provide presenter-ready metadata from signed YouTube TV tiles without an additional network call. On Video add public optional String fields channel, published, views, duration. Keep Video::new compatible. Do not show unrelated or guessed labels. Consult upstream vendor MediaServiceCore and existing fixtures, preserve Unicode, filter badges/untrusted text and test missing or ambiguous forms. Document exact coupling.

## Done when

- [ ] Fields mapped and tested from realistic TV fixtures, no extra calls or copied provider data.
- [ ] Scoped checks, doc links and self-review clean.

## Notes / evidence

Own only packages/youtube-source/src/{tv,lib}.rs, packages/youtube-source/tests/fixtures/tile*.json, docs/specs/youtube-source.spec.md and this task file. No Git writes, device, browser, credentials, network, cleanup or other files. Report any downstream build breaks to me.

### 2026-12-12 · Attempt 1 · Codex worker (OpenAI GPT-6)

Plan: document the two-line TV layout, implement optional display labels, verify synthetic fixtures and scoped checks. MediaServiceCore V2 Metadata treats these as generic lines, so require structural evidence and keep unknown combinations absent.
