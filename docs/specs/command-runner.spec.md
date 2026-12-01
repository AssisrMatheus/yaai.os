---
description: How non-blocking command submission, task ownership, cooperative cancellation and keyed pacing deliver results to TEA.
tags: [specs, tea, commands]
---

# Command runner

The runtime accepts plain command descriptors from a TEA update. The composition root supplies the service interpreter. A worker executes descriptors, and the host maps each terminal outcome back to the initiating model. See [[best-practices/tea.rules]].

## Rules

- One runner owns one serial worker. Bound accepted outstanding tasks, including queued work and unread completions, by the configured positive capacity. Submission is non-blocking. If full, closed or duplicating a live task identity, return the original descriptor to the caller for explicit rejection or retry.
- A task identity combines its owner with a request generation supplied by that owner. The host registers a task as visible when submission succeeds. It remains visible until its terminal message is taken. A hidden screen retains ownership. Removing a screen cancels every task of that owner.
- A single terminal outcome for each accepted descriptor carries its original identity and either the interpreter result (including service errors), cancellation, or a caught unwinding panic. Cancellation and the worker's first irreversible operation compete for the same atomic claim. Cancellation wins while the task is active. A worker that wins the commit claim must deliver the interpreter's actual result or panic even if the owner cancels the task or disappears before the write returns. A worker that loses the claim must skip the write. Work without an irreversible operation remains cancellable until the worker claims completion. Cancelled queued work skips the service. External calls have bounded deadlines. A service reconciles an ambiguous external failure against its authoritative data.
- A worker may post a thread-safe wake event after buffering a terminal outcome. Taking one ready result uses a non-blocking receive. The UI host drains at most its own per-turn budget and routes results as messages. Dropping the runner requests cancellation and closes the input without joining on the UI thread. Explicit shutdown returns a worker handle for joining away from the UI.
- Each pacing instance belongs to one owner, key and policy. Its caller supplies nondecreasing elapsed time. Debounce replaces the pending descriptor, returns the superseded one for cancellation and restarts the quiet interval. Leading throttle accepts the first item, then rejects items during its cooldown. A sliding rate limit counts accepted issues within the preceding interval.
- FIFO queue releases its oldest item on a poll. Batch releases up to its positive size limit when that size, available capacity or its oldest item’s maximum wait is reached. Debounce releases on the quiet deadline. Every queue is bounded. Rejected, superseded or explicitly cancelled values return to the owner for settlement. A host polls when its owned deadline fires or a new issue makes work ready, and handles runner backpressure for each released descriptor.
- Test the actual headless TEA dispatch path with a preallocated model and an effect-free focus update. Compare owned in-place update against cloning that same model per input, with allocations counted around each complete loop.

## Covers

- `packages/command-runner/`

## References

- [Schooler task wrapper](https://github.com/AssisrMatheus/schooler/tree/f1b273a98dddbaf24e8d72d8f280b2b310234efd/packages/teakit/task)
- [TanStack Pacer](https://github.com/TanStack/pacer)
