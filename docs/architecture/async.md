---
description: How work moves from pure update to a service and back.
tags: [architecture]
---

# Commands, cancellation and pacing

Input immediately updates the model and describes a command. Allocate a request ID and owner generation in update, retain the confirmed value and expose the pending task. The runner accepts a descriptor, runs service work on a bounded worker and returns exactly one terminal outcome, including panic or cancellation. A foreground continuation may deliver a message but must never perform blocking work.

The runtime owns task handles and cooperative cancellation, including a parent scope for screen teardown. Cancel is a typed intent. Queued work can be removed; the worker and the owner compete for one atomic state before an irreversible write. Once the worker claims commit, the runner delivers the actual write outcome. Distinguish a committed operation from cancellation before commit. A stale success or failure must never overwrite a newer selection. Reconcile by authoritative read when persistence may have committed.

Select pacing by operation key. Debounce a trailing search; throttle repeated progress events; rate-limit calls to a provider; queue writes in order; batch compatible reads. Define burst size, queue bound, overflow behaviour, completion and cancellation per policy. Use injected timestamps in tests. Keep command issuance separate from view and frame ticks.

GPUI foreground tasks and background workers have distinct executors. Dropping a GPUI task cancels it; dropping a Tokio join handle detaches it. Retain explicit cancellation ownership across either boundary. Use one executor bridge at the composition root when asynchronous dependencies require Tokio. See [[architecture/tea]] and [[best-practices/rust-async.rules]].

The bounded serial worker and pacing policies are specified in [[specs/command-runner.spec]].
