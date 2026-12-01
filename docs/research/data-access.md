---
description: Research on how the service layer reaches device data and external sources.
tags: [research, data]
---

# Data access

Research only. Read 2026-12-01. **Inference** marks a reading of the evidence, not a statement by the source.

## Evidence

- Fowler's Repository mediates between domain and data mapping through a collection-like interface; Service Layer defines the application boundary and coordinates responses.
- Diesel builds queries in Rust types checked at compile time, and its connections are synchronous.
- SQLite allows one writer at a time; WAL mode lets readers proceed alongside it.

## Implications

**Inference.** A synchronous query builder on a dedicated worker thread keeps blocking calls off the UI and async executors (BP-RUST-083). One writer per store matches SQLite's model. This is a proposal only: no schema exists until a data-model spec does.

The scaffold applies the shape without a store. `TitleSource` and `SelectionRepository` are ports, implemented in memory, and the service receives both ([[specs/example-service.spec]]).

## Alternatives

Diesel expresses schema-derived query composition in Rust. SQLx validates literal SQL against a database or prepared metadata. SeaQuery builds SQL dynamically without equivalent schema-derived compile-time checks. For a scaffold without persistent tables the critical difference is the future repository seam. Compare [[adr/0018-sqlite-query-builder.adr]].

## Open

- Diesel versus another query builder, and the worker's queue bound, wait for the data-model spec.

## References

- [Repository](https://martinfowler.com/eaaCatalog/repository.html)
- [Service Layer](https://martinfowler.com/eaaCatalog/serviceLayer.html)
- [Diesel guides](https://diesel.rs/guides/)
- [SQLite WAL](https://www.sqlite.org/wal.html)
- [SQLx checked SQL](https://docs.rs/sqlx/latest/sqlx/macro.query.html)
- [SeaQuery builder](https://docs.rs/sea-query/latest/sea_query/)
