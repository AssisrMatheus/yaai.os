---
description: Which layer owns a decision, a dependency or an effect in the app and each plugin.
tags: [best-practices, architecture, layers]
---

# Four-layer dependencies

The composition root wires UI, services, adapters and repositories following [[architecture/layers]] and [[invariants/layers.invariants]]. Use the seam criteria in [[best-practices/module-design.rules]] whenever introducing an interface.

### BP-LAYER-001: Enforce the directed package graph

A pure UI crate describes commands. Its runner may depend on service ports. Services depend on injected ports and domain types. Adapters implement external-system ports and repositories implement data ports. Exclude renderer dependencies from services, adapters and repositories, and exclude concrete database and provider implementations from UI and services. Verify the transitive closure, including enabled feature dependencies.
Why: a single indirect import can give a screen a route around service validation or put a renderer into a headless service.
Check: lint

### BP-LAYER-002: Put business decisions in services

Put decisions such as accepting a playback plan, applying a household preference and reconciling shared facts in a service. The UI decides the user flow. Adapters translate protocols and repositories own reads, writes and transactions.
Why: two themes exposing the same operation must reach the same business result.
Check: review

### BP-LAYER-003: Construct implementations at the composition root

Inject functions, service dependencies, repositories and adapters. Build concrete clients once at the application or plugin composition boundary. A service never constructs another service. Test the same entry point with an in-memory repository or fake adapter.
Why: provider changes and headless testing must not require changing business logic.
Check: review

### BP-LAYER-004: Choose dispatch according to the caller

Prefer a concrete function, closure or generic dependency where the type is known. Use erased dispatch only where heterogeneous registration requires it and document any allocation on hot calls. Introduce a seam when a second implementation is justified, including a test fake.
Why: registering heterogeneous contributions has a real runtime cost that ordinary calls need not share.
Check: review

## Covers

- `apps/`, `packages/` (composition roots and layer dependencies)

## References

- [Rust design patterns](https://refactoring.guru/design-patterns/rust)
- [Refactoring techniques](https://refactoring.guru/refactoring/techniques)
- [Code smells](https://refactoring.guru/refactoring/smells)
- [Service Layer](https://martinfowler.com/eaaCatalog/serviceLayer.html)
- [Repository](https://martinfowler.com/eaaCatalog/repository.html)
