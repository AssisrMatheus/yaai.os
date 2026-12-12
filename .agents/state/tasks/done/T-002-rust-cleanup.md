# T-002: Require periodic Rust build cleanup

- Goal: G2, limit Rust build disk use
- Agent: main session
- Oracle: bin/doc-links check passes and a fresh reader identifies when and how to safely clean a 32 GiB debug directory
- Attempts: 1/3
- Depends on: none

## Objective

Require periodic cleanup without rebuilding on every session.

## Done when

- [x] Instructions and orchestration skill point to the same cadence and safe cleanup procedure.
- [x] First check is recorded in the task log and unrelated artifacts remain.

## Notes / evidence

Scope covers AGENTS.md, docs/agents.md, yaai-orchestrate, state and local debug artifacts.

## Questions

None.

## Attempt log

### Attempt 1, 2026-12-12, main session (Codex Astra)

Selected a seven-day interval and 20 GiB floor. cargo metadata confirmed local directories. du -sk target/debug returned 33267288 KiB. cargo clean --profile dev --dry-run -v targeted only debug. Preserve the bundled playback directory.

The owner clarified that the pass belongs between tasks. Replaced the proposed calendar interval before commit. After confirming idle use, moved the playback bundle aside, ran cargo clean --profile dev and restored the bundle. du -sk target/debug returned 379748 KiB. Release, downloads and captures remained.

### Validation 2026-12-12, Codex Astra, attempt 1, PASS

Fresh reader verified 42b1653..df97dd6 against the task, private Cargo paths and preserved artifacts. bin/doc-links check passed with zero findings. Both entry points led to the idle boundary and threshold.

### Closed 2026-12-12, orchestrator

PASS. After verification du -sk target/debug reported 751572 KiB, below threshold. No further cleanup due.
