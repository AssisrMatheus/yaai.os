---
description: How agents start, coordinate, verify and hand off engineering tasks in this checkout.
tags: [repo, agents, workflow]
---

# Agent runbook

Use this procedure for repository work across runtimes. It governs how contributors work here. App behaviour belongs in the governing pages routed by [[SKILL]]. Follow [[repo/workflow]] for docs-first development and [[repo/delegation]] for dispatch.

## Start or resume

1. Read root `AGENTS.md`. Identify your role and the owner's current objective. Read only the relevant governing pages through [[SKILL]].
2. The main session opens `.agents/state/progress.md`, the latest linked handoff and `mail/orchestrator.md` under that same state directory. Check pending decisions, failed attempts, dependencies and live jobs before scheduling. Workers open their assigned task, previous attempts and `mail/T-NNN.md` before each attempt.
3. Compare records with `git status --short`, staged and unstaged diffs, recent commits and actual job state. Identify owners of partial edits. Preserve unrelated changes. Reconcile stale records before reassigning files or restarting jobs.
4. State the job, limits, acceptance check and next action. Resume by ID. If the brief or operating instructions changed, notify active agents and confirm receipt before affected work continues. Rebrief a replacement from files if context is stale.

## Responsibility

The main session orchestrates, plans and usually implements. Keep chained work together. Use an explorer for read-only discovery, an analyst for a bounded change and an architect for difficult decisions, missing checks and escalation. Use a separate, fresh validator for acceptance, including main-session implementations. These are responsibilities available through [[repo/agent-runtimes]].

Only the orchestrator assigns scopes, creates or moves tasks, reconciles progress, closes work and commits. Workers request changes to scope or criteria by mail. Validators judge independently and leave implementation untouched. Record explicit owner exceptions and the checks actually performed. If independent review is unavailable, report validation pending.

## Tasks and dependencies

Paths below are relative to `.agents/state/`. Commit the records needed for recovery. Keep raw logs, captures, transcripts and caches in ignored repository-root `work/`. Summarize decisive evidence in Git so a clean checkout suffices. Omit secrets.

- Allocate the next unused permanent ID across all states and history. Copy `tasks/template.md` to `tasks/open/T-NNN-slug.md` and create `mail/T-NNN.md` with an inbox heading. Refer to the ID across moves. Never recycle it.
- Give each independently verifiable outcome one task. Define observable **Done when** criteria before implementation. Keep optional execution steps separate. Split independent ownership, dependencies or separately testable outcomes into children. List children on the parent and prerequisites on each dependent. Check for cycles. Close the parent only after children and the integrated parent check pass.
- Open includes queued, running, waiting on dependencies and awaiting validation. Dispatch only ready tasks. Record owner-only questions with date, options, recommendation, impact and eventual answer in the task. Surface unresolved cross-task questions in progress. Follow [[repo/workflow#Decide before asking]] and continue unrelated work.
- Move exhausted tasks to `tasks/blocked/`, then back to open after escalation. Move accepted tasks to `tasks/done/`. Use `git mv` for tracked files, retaining the basename. Keep one copy per ID and leave the mailbox in place.

## Dispatch and communication

Use `yaai-delegate` with the task ID, goal, relevant docs, dependencies, inbox, attempt number, oracle and explicit writable and excluded paths. Include task-log and mailbox ownership. Give each file and exclusive resource one writer at a time. Serialize shared changes or integrate them centrally. Read-only agents return entries for the orchestrator to append.

Use `yaai-mail` for dependencies, conflicts, findings, scope requests and decisions. Address responsibilities by ID. Chat can wake the recipient. Record actionable information in files before relying on delivery. The orchestrator drains its inbox at startup, after events and before stopping.

## Attempts

The implementer appends one dated entry per started approach and increments Attempts once. Include role, provider/model, approach, changed paths, exact oracle, observed output, evidence path, lesson and next action. Preserve successes and failures. A continuation of the same attempt keeps its number. Reconstruct interrupted attempts from partial diffs and logs, flag unknowns and inspect before retrying. Validation consumes no implementation attempt.

Return at most eight lines using the [[repo/delegation#Brief template]] envelope. Include ID, attempt, changed files, checks with verdicts, evidence, governing docs and open issues. For implementation, DONE means READY FOR VALIDATION. Mark owner-dependent blocks NEEDS OWNER. PARTIAL describes unfinished scope. Only the validator reports an acceptance PASS or FAIL.

## Oracle and run records

Define an exact command or repeatable observation with inputs and expected outcome. Prefer a mechanical check. Ask an architect to design a missing check before work begins. Preserve cases, flags, baselines, tolerances and errors. Never hard-code success. If the measure is wrong, retain the failure, obtain a separate reviewer or owner decision, record the correction separately and revalidate.

For expensive suites, use `work/runs/<short-HEAD>-<16-hex-input-digest>/<suite>.{lock,log,result}`. Fingerprint tracked edits, untracked inputs, lockfiles, binaries, command and flags, tool versions, configuration, fixtures and relevant hardware. Under an exclusive suite lock, recheck identity, reuse a complete matching record or run once, save the log, publish the result last and release the lock. Without reliable hashing or locking, serialize and run fresh. This is a manual protocol.

Start the result with `PASS <suite>` or `FAIL <suite>`. Include command, exit code, UTC start/end, revision, digest and meaningful summary including failing case, expected and actual. Reject stale, ambiguous, incomplete, timed-out or killed runs. An interruption leaves the verdict unknown.

## Validate and retry

After deterministic checks and applicable self-review, use `yaai-validate`. Independent review covers the match between the task, evidence and actual diff. Reuse verified measurements only for identical inputs. Recheck affected criteria after changes.

- PASS requires evidence for every criterion. Resolve blocking questions, promote durable findings, append a dated closure with verdict, evidence and remaining limits, then move, refresh progress and commit by scope per [[repo/commits]].
- FAIL identifies the gap and reproduction. Below three attempts, record a changed approach and brief the next attempt with prior evidence. Never repeat an unchanged failure.
- At three unsuccessful attempts, stop retries and move to blocked. Give an architect the objective, oracle, diff, all attempts and validation findings. Append diagnosis, revised approach or split, risks and decision. Record who authorized any new budget and why. Preserve prior counts and history. Resume only once the obstacle has a concrete resolution.

## Events and continuity

On each completion or message, inspect the result, release resources, update records and notify dependents. Fill available capacity with ready, disjoint work. Wait for events when nothing is ready. Follow runtime wait instructions. Track each job's task, owner, handle, start time, reserved resources, output, expected result and next action. Confirm termination before reusing a device, port, build directory or checkout.

Update progress on every transition. Count task files from disk per state, excluding placeholders. List objective, goals, owners, running jobs, blockers, owner questions, recent completions and ordered next work. Remove finished jobs. Preserve reusable findings with reproduction and uncertainty in [[research/SKILL]], contracts in [[specs/SKILL]] and qualifying decisions in [[adr/SKILL]]. Keep agent procedures here and in skills.

Before every session ends or context runs low, finish a safe step, save attempts and pending checks, route mail and write `handoff/YYYY-MM-DD-topic.md` with a unique suffix if needed. Link it from progress. Lead with owner actions, then landed IDs and commits, evidence, uncommitted paths and owners, running jobs, ordered next actions, decisions and caveats. Preserve the checkout. A replacement must be able to resume without chat.

## Rust build cleanup

The orchestrator must run a cleanup pass after verifying each task, before starting the next task or handing off. For overlapping tasks, combine pending passes at the next idle boundary. A pass measures disk use and cleans only when the threshold is reached.

1. From the workspace root, confirm with `cargo metadata --no-deps --format-version 1` that the target and build directories resolve to this checkout's private `target/`. Measure `du -sk target/debug`. A missing directory counts as zero.
2. Below 20 GiB (20,971,520 KiB), keep the warm build. At or above that threshold, cleanup is required at the next idle point. Coordinate exclusive access with other sessions. Wait for builds, tests, tools and jobs using these outputs to finish.
3. Inspect `cargo clean --profile dev --dry-run -v`. Confirm the affected paths are disposable debug outputs. Preserve any unrelated files before running `cargo clean --profile dev`. Restore preserved files and verify the size afterwards. Keep release builds, captures, downloads and global Cargo caches. Never run an unqualified clean for this procedure.
4. Record the measured size and outcome in the task log, including the final size after cleanup. If ownership, contents or activity prevent safe cleanup, record the blocker in progress and the handoff and retry at the next safe boundary.
