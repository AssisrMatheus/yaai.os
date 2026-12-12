# T-001: Set up the agent workflow

- Goal: G1, recover engineering work across sessions
- Agent: main session
- Oracle: bin/doc-links check exits 0 and a fresh reader can locate recovery, retry and acceptance procedures without chat
- Attempts: 1/3
- Depends on: none

## Objective

Adapt the supplied multi-agent runbook to this repository's instructions and skills.

## Done when

- [x] Agent entry points lead to task, mail, validation and handoff procedures.
- [x] A fresh reader can recover the session and explain escalation.
- [x] Docs links pass and app invariants remain untouched.

## Notes / evidence

- Write scope: agent guidance, skills, state, docs routing and local artifact exclusion.
- References: docs/agents.md and docs/repo/workflow.md.

## Questions

None.

## Attempt log

### Attempt 1, 2026-12-12, main session (Codex Astra)

Added the runbook, session records and skills. Kept mutable records in .agents/state so task moves preserve docs routing. Initial bin/doc-links check docs/ passed. Next, verify the complete route.

### Validation 2026-12-12, Codex Astra, attempt 1, PASS

Fresh reader inspected 8a6a175..d1dd975. Both indexes led to the runbook. The reader recovered the active task through progress, handoff and inboxes, identified the three-attempt stop and architect escalation, and distinguished validation from closure. No invariant changes. bin/doc-links check exited 0 with zero findings.

### Closed 2026-12-12, orchestrator

PASS. Formatting and diff checks passed. Git excludes local run artifacts. Recording and locking runs remains a manual procedure.
