---
description: Persistent device data and protected account authorization.
tags: [specs, data, security]
---

# Device store

SQLite is the durable device store. Diesel owns typed queries on the existing background session worker (ADR 0018).

## Rules

### Connection and migrations

- Open a database named `device.sqlite3` in the platform's per-user application data directory for yaai.os, never the current directory. Create the directory when needed.
- Apply embedded ordered Diesel migrations before queries. Bundle SQLite so installed applications need no system SQLite dependency.
- Every connection enables foreign keys, secure deletion of removed cells, and a bounded five-second busy timeout.
- Storage failures are recoverable errors, not an instruction to silently discard data or fall back to memory. Retry a failed save of a newly issued or rotated credential before accepting the session, without requesting another device grant while the application remains open.

### Authorization

- The `youtube_authorization` table has a text primary key `client_id` (the provider's OAuth client identifier) and a non-empty text `credential` containing the refresh token directly. Session credentials are local device data, not user passwords. Do not use the operating system credential store or persist access tokens or client secrets.
- Replace the legacy encrypted authorization schema with an ordered migration. Discard only the legacy authorization rows; users sign in again once. Never log session credentials or include them in diagnostics.
- Restrict the database file to its owner on Unix before storing session data; on Windows use the per-user application data directory's access controls.
- One row per configured OAuth client, atomically replaced after authorization and refresh. Delete the row on explicit sign-out or definitive provider revocation. Retain it on transient errors. Screen entry attempts restoration before showing sign-in.
- Future settings, profiles and credentials receive their own schema migrations and lifecycle rules. No unrelated user information is collected in the MVP.

## Covers

- `apps/native/build.rs`

- `apps/native/src/device_store.rs`
- `apps/native/migrations/`
- `apps/native/src/youtube.rs`
