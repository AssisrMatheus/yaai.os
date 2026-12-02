---
description: Proposed data-access mechanism for on-device SQLite.
tags: [adr]
status: accepted
---

# Use Diesel's typed builder on a database worker

Accepted on 2026-12-02 by the owner. Use SQLite on a dedicated worker and Diesel's schema-typed query builder for repository queries. Keep row mapping and migrations behind the repository seam. The device store persists authorization and supports future settings and profile data.

## Considered options

SQLx checks SQL literals against a database or prepared metadata and integrates well with async runtimes. SeaQuery composes SQL without the same schema-derived result checking. Diesel's synchronous execution makes worker isolation a requirement and avoids blocking the UI.

## Consequences

Before adding a real table, write a data-model spec and perform the repository's data review. Check the complete target-specific dependency graph and the native SQLite linkage before shipping the driver.
