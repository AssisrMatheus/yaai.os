---
description: How code shapes, migrates, queries and writes a data store, stated stack-neutral, for when a store and its data-model spec exist.
tags: [best-practices, data, store, old]
superseded_by: '[[best-practices/data-store.rules]]'
commit: pending
---

# Data store

No data store is chosen yet. These rules apply from the first change that adds one: a database, an embedded store, or
any store that keeps data across runs. Its data-model spec will live in [[specs/SKILL]]; the spec decides names, ids
and indexes, and these rules decide how code follows it. Order of priority: correct, then fast, then readable; when the
fast form is less readable, take it and comment why. Validation and adapters are in [[best-practices/data-boundaries.rules]],
caching in [[best-practices/caching.rules]], connection helpers in [[best-practices/security.rules]].

## The store and its services

### BP-STORE-001: Pass the store handle to the service

A service receives the store handle (a pool, a connection, an embedded store) as an argument from the composition root and owns every query and transaction made through it; no code reads a global handle.
Why: the service is tested against a fresh store and every query has one owner ([[best-practices/module-design.rules#BP-MOD-010: Accept dependencies, do not create them]]).
Check: review

```rust
/// Lists the titles of a library, newest first.
pub async fn list_recent(store: &Store, library: LibraryId, page: Page) -> Result<Vec<Title>, ListError> {
    // ...
}
```

### BP-STORE-002: Keep queries out of transport adapters

A command, handler or IPC endpoint calls a service; it holds no query, no transaction and no store handle.
Why: a query in an adapter skips the service's validation and transactions and is copied by the next entry point.
Check: review

### BP-STORE-003: Write only the tables your service owns

A service writes only the tables of its own namespace; data in another namespace changes through that namespace's service.
Why: each table has one writer to reason about.
Check: review
