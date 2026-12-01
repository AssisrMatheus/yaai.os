---
description: Where to add business logic, data access, external integrations and UI.
tags: [architecture]
---

# The four layers

The app is the composition root. Construct dependencies there once, inject them into services and register each plugin's contributions. A theme chooses its navigation and the contributions it exposes. A plugin may supply several kinds of contribution.

| Layer        | Owns                                                                                  | May call                                          |
| ------------ | ------------------------------------------------------------------------------------- | ------------------------------------------------- |
| UI           | Model, typed messages, pure update and view                                           | Command descriptors interpreted off the UI thread |
| Services     | Business decisions, validation, cache and reconciliation                              | Injected repository and adapter interfaces        |
| Adapters     | One external system, including OS app launching, player control or source negotiation | The external protocol or native API               |
| Repositories | Device data, SQLite queries and transactions                                          | The database driver                               |

A service accepts functions or a generic dependency when the caller knows its type. Erasure is confined to a heterogeneous registry entry where runtime lookup needs it. A fake counts as a second implementation. A service never constructs another service. The composition root can reach concrete implementations. Shared shipped code must support non-Unix hosts.

Read [[best-practices/module-design.rules]], [[best-practices/data-boundaries.rules]] and [[best-practices/data-store.rules]] before adding a seam.

See [[best-practices/layers.rules]], [[specs/plugin-registry.spec]] and [[adr/0015-bundle-plugins.adr]].

## References

- [Rust design patterns](https://refactoring.guru/design-patterns/rust)
- [Refactoring techniques](https://refactoring.guru/refactoring/techniques)
- [Code smells](https://refactoring.guru/refactoring/smells)
- [Service Layer](https://martinfowler.com/eaaCatalog/serviceLayer.html)
- [Repository](https://martinfowler.com/eaaCatalog/repository.html)
- [Dependency injection and composition](https://martinfowler.com/articles/injection.html)
