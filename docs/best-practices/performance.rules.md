---
description: How speed, size and load are prioritised, budgeted and measured, and which levers apply to user-facing surfaces.
tags: [best-practices, performance]
---

# Performance

Language-level hot-path rules are in [[best-practices/rust-ownership.rules]]; tool start-up budgets are in
[[best-practices/tooling-cli.rules]].

## Priorities and measurement

### BP-PERF-001: Keep results before speed

Correct results, invariants and the order of effects come first, performance second, idiom and brevity third; speed never buys a different result.
Why: a fast wrong answer is a bug.
Check: review

### BP-PERF-002: Back every speed claim with a measurement

A change made for speed records before and after figures on the same host, the same input and the shipped profile, with the command used.
Why: a change "for speed" without a figure is a style change.
Check: review

### BP-PERF-003: Name the limiting factor

State why the result is X and not half of X: which resource limits it.
Why: without the limit, the next optimisation is a guess.
Check: review

### BP-PERF-004: Budget each path on its slowest target

For each bounded UI region record live elements, release profile, target device, refresh period, stimulus, latency percentile and missed refresh limit. State any unmeasured target explicitly.
Why: A desktop measurement cannot bound input latency on a TV.
Check: review

### BP-PERF-005: Keep a regression case for expensive paths

An expensive path keeps a benchmark or counting test that fails when it regresses past its budget.
Why: performance regresses silently otherwise.
Check: test

### BP-PERF-006: Let measured speed override a lint

When a lint's preferred form costs measured time on a hot path, take the faster form with `#[expect(<lint>, reason = "measured: <figure, where recorded>")]` on the smallest item.
Why: performance outranks idiom, but only with evidence.
Check: review

### BP-PERF-007: Configure the release profile once

Set the release profile (optimisation level, LTO, codegen units) at the workspace; crates do not override it, and changing it needs a measurement.
Why: one profile means one set of numbers to compare.
Check: review

### BP-PERF-008: Judge speed on a release build

Measure and judge performance on a release or production build, never a development build.
Why: development builds carry diagnostics and skip optimisation.
Check: review

### BP-PERF-009: Distinguish target measurements from field observations

Report hardware, compositor, presentation timing source and refresh rate. Track actual field latency distributions when available. Keep the controlled hardware baseline for regression comparisons.
Why: A headless compositor and a real display measure different parts of the input path.
Check: review

## User-facing surfaces

### BP-PERF-010: Measure focus and scroll through presentation

Measure from input receipt to the first displayed frame reflecting it. Report p95 and missed refreshes at several live element counts. State sample count, warmup and the missed-refresh definition. Label submit-time proxies separately. Count parent collection rerenders for isolated focus moves.
Why: Average update CPU time can hide both tail latency and repeated paints.
Check: test

### BP-PERF-011: Measure the cost of a heavy dependency

Compare installed bytes, startup and peak working set on affected targets before and after a heavy dependency. Include external native libraries where the platform requires them.
Why: An unchanged Rust binary size can hide significant native dependencies.
Check: review

### BP-PERF-012: Issue heavy work on demand

Acquire players, decode images and read large collections only in response to the visible region or explicit, bounded prefetch intent. Perform the work through cancellable commands.
Why: Opening the home screen need not pay the startup cost of every contributed feature.
Check: review

### BP-PERF-013: Mount large surfaces incrementally

Build a bounded initial viewport. Schedule remaining visible or overscan work within the documented per-frame budget and cancel it if the region closes.
Why: Constructing thousands of elements in one update can stall the first interaction.
Check: test

### BP-PERF-014: Virtualise every long or unbounded collection

Materialise only visible items and bounded overscan. Retain logical identities for all items so remote navigation and accessibility can reveal the next target. Enforce a live-element ceiling as total collection size grows.
Why: A million-item catalogue should not create a million live renderer elements.
Check: test

### BP-PERF-015: Pause presentation work off screen

Stop frame requests and purely visual polling for hidden surfaces. Retain ownership of pending commands and deliver results to hidden but live screens.
Why: Invisible repaints cost power while indiscriminate cancellation loses results.
Check: test

### BP-PERF-016: Keep input and UI execution non-blocking

Input binding sends a message; update emits commands. Execute blocking OS calls and heavy CPU work on a worker. A future polled on the UI executor cannot contain blocking work.
Why: A single blocking poll delays the next remote input.
Check: review

### BP-PERF-017: Memoise only with a reason

Add manual memoisation only where a measurement or the compiler's bail-out shows a need, with a comment saying which.
Why: unneeded memoisation hides dependencies and goes stale.
Check: review

### BP-PERF-018: Measure before tuning linking and features

Change dependency features, code generation or linking for size only after inspection of the shipped result identifies the dominant cost. Recheck the result on each affected platform.
Why: Unmeasured tuning can move costs into startup or native libraries.
Check: review

### BP-PERF-019: Count heap allocations in a bounded hot path

Warm the model and its bounded buffers, then measure allocations around repeated focus updates. Set the per-update budget to zero for this path. Measure renderer arena use separately from application heap allocations; an element count alone cannot prove either.
Why: cloning a model or allocating a temporary vector for every remote repeat creates avoidable latency.
Check: test

### BP-PERF-020: Require evidence before introducing a custom element

Record an equivalent generic and custom implementation on the same target. Check focus, input, accessibility and content semantics against the same cases. Adopt the custom surface only if the generic version misses the measured budget and the replacement meets it.
Why: taking over layout and hit testing adds responsibilities that a faster paint alone cannot justify.
Check: review

## Covers

- `apps/`, `packages/`, `tooling/` (hot paths, budgets, benchmarks and release artifacts)
- `Cargo.toml`

## References

- [GUI benchmark method and source](https://github.com/zortax/gui-bench)
- [Emil Kowalski’s design engineering skills](https://github.com/emilkowalski/skills/tree/cdc447ac47ade70daa931b5134a56f9ba0b26e95/skills)
