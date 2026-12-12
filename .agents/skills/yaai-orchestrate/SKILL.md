---
name: yaai-orchestrate
description: Start or resume a main session, schedule tasks, process job events, recover interruptions and leave a handoff.
---

# Coordinate a session

1. Follow `docs/agents.md#start-or-resume`. Open `.agents/state/progress.md`, its latest handoff and `.agents/state/mail/orchestrator.md`. Reconcile the checkout before claiming work. Retry deferred Rust cleanup at the next idle point.
2. Select or create the task from `.agents/state/tasks/template.md`. Record prerequisites, owner, exclusive paths and acceptance check. Run `yaai-workflow` for the change.
3. Keep shared context local. Use `yaai-delegate` for eligible slices. Record jobs before waiting. On events, process `yaai-mail`, inspect diffs and logs, reconcile attempts and schedule newly ready tasks.
4. Run scoped checks and applicable self-review. Request a fresh `yaai-validate` review. Apply `docs/agents.md#validate-and-retry` before retrying, escalating or closing.
5. Before starting the next task or handing off, run the cleanup pass in `docs/agents.md#rust-build-cleanup`. Refresh progress from disk. Run `find .agents/state/tasks/open -name 'T-*.md' -type f | wc -l` and repeat for blocked and done. Check each ID appears once.
6. Follow `docs/agents.md#events-and-continuity` even on interruption. Link the new handoff, check for unowned changes and report the observed state.
