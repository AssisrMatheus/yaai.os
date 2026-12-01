---
description: Research on one source of truth across screens and optimistic updates with rollback.
tags: [research, data, tea]
---

# Shared data and optimistic updates

Research only. Read 2026-12-01. **Inference** marks a reading of the evidence.

## Evidence

- TanStack Query's optimistic update pattern snapshots the previous value, applies the new one, rolls back on error and refetches when the mutation settles.
- Elm keeps one model per program, changed only by `update`.

## Implications

**Inference.** A screen model keeps the confirmed value next to the optimistic one. On failure or cancellation it restores the confirmed value. After settling it may reconcile from the service's authoritative read. Data shared across screens stays in the service and repository, and each screen holds only its own projection (BP-MOD-018).

The sample library follows this shape ([[screens/sample-library.screen]]).

## References

- [Optimistic updates](https://tanstack.com/query/latest/docs/framework/react/guides/optimistic-updates)
- [Elm architecture](https://guide.elm-lang.org/architecture/)
