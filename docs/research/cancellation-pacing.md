---
description: Research on cooperative cancellation, commit races and pacing policies for commands.
tags: [research, async]
---

# Cancellation and pacing

Research only. Read 2026-12-01. **Inference** marks a reading of the evidence.

## Evidence

- Dropping a future drops its state. Dropping a Tokio `JoinHandle` detaches the spawned task. Aborting a running task takes effect when the runtime can regain control; blocking work must cooperate.
- `CancellationToken` signals cancellation that tasks poll or await.
- TanStack Pacer separates debounce, throttle, rate limit, queue and batch policies, each with its own options.

## Implications

**Inference.** Cancellation cannot undo a write that already landed. A service therefore claims the commit atomically against cancellation immediately before the irreversible step and reports `CancelledBeforeCommit` or `Committed`. When a cancel races a commit, the caller reconciles with an authoritative read. A UI model also discards stale results by request token (BP-RUST-092).

These rules are in [[architecture/async]], [[specs/command-runner.spec]] and [[specs/example-service.spec]].

## References

- [Tokio JoinHandle](https://docs.rs/tokio/latest/tokio/task/struct.JoinHandle.html)
- [tokio-util CancellationToken](https://docs.rs/tokio-util/latest/tokio_util/sync/struct.CancellationToken.html)
- [TanStack Pacer](https://github.com/TanStack/pacer)
