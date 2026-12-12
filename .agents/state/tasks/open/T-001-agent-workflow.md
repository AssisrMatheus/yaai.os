# T-001: Set up the agent workflow

- Goal: G1, recover engineering work across sessions
- Agent: main session
- Oracle: bin/doc-links check exits 0 and a fresh reader can locate recovery, retry and acceptance procedures without chat
- Attempts: 1/3
- Depends on: none

## Objective

Adapt the supplied multi-agent runbook to this repository's instructions and skills.

## Done when

- [ ] Agent entry points lead to task, mail, validation and handoff procedures.
- [ ] A fresh reader can recover the session and explain escalation.
- [ ] Docs links pass and app invariants remain untouched.

## Notes / evidence

- Write scope: agent guidance, skills, state, docs routing and local artifact exclusion.
- References: docs/agents.md and docs/repo/workflow.md.

## Questions

None.

## Attempt log

### Attempt 1, 2026-12-12, main session (Codex Astra)

Added the runbook, session records and skills. Kept mutable records in .agents/state so task moves preserve docs routing. Initial bin/doc-links check docs/ passed. Next, verify the complete route.
