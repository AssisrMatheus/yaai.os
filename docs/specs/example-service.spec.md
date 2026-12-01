---
description: The sample library's example service, its source and repository ports, and their in-memory adapters.
tags: [specs, services, data]
---

# Example service

The service behind [[screens/sample-library.screen]]. It is injected with a fake external catalogue adapter and a
separate in-memory selection repository, and holds no UI state. See [[architecture/layers]] and [[architecture/async]].

## Rules

- `TitleSource` is the external catalogue port and `SelectionRepository` the device-store port. Only domain values cross them, and both have an in-memory implementation.
- The fixture catalogue holds 10,000 placeholder titles derived from their position, and accepts only canonical ids.
- `page` returns at most `MAX_PAGE` titles from the requested offset; `count` reports the catalogue size.
- `save_selection` rejects an id outside the catalogue before any write.
- `save_selection` calls its commit guard exactly once after validation and immediately before the repository write. The Linux interpreter atomically claims commit through the runner at this boundary. A guard that blocks the write returns `CancelledBeforeCommit` and preserves the store. Once the claim succeeds, the service returns the repository error or `Committed`, including when a cancellation arrives before the write returns.
- `confirmed_selection` is the authoritative read the caller uses to reconcile after a failure or a cancellation that raced a commit.
- Request identities, optimistic values and stale-result discard belong to the screen's model, not the service. The service does not depend on `yaai-tea`.

## Covers

- `packages/repositories/`
- `packages/adapter-memory/`
- `packages/services/`
