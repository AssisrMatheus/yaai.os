---
name: yaai-validate
description: Independently accept or reject a completed implementation in a fresh session using its task, diff and oracle.
---

# Validate a task

1. Start fresh without the implementer's chat. Decline self-review as independent validation. Read `docs/agents.md#validate-and-retry`, the assigned task, inbox, attempt history and governing pages.
2. Inspect the actual staged, unstaged, new and committed files against the assigned base. Check scope, regressions, documentation and changes to the measuring instrument. Treat the worker report as a claim.
3. Reproduce the oracle or verify the complete input identity and result under `docs/agents.md#oracle-and-run-records`. Compare each criterion with concrete evidence. Report BLOCKED if the measurement is unavailable.
4. Append the entry below only if assigned the task log. Otherwise return it to the orchestrator for transcription. Leave implementation, criteria, attempt count and task location unchanged.

   ```markdown
   ### Validation YYYY-MM-DD, provider/model, attempt N, PASS or FAIL

   - Revision and reviewed diff or run key
   - Criterion, command or observation, expected and actual result, evidence
   - Gaps, reproduction and required correction, or none
   ```

5. Return the verdict and evidence in at most eight lines. A failed criterion requires a fresh review after correction.
