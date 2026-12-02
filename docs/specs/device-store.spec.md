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

- The `youtube_authorization` table has a text primary key `client_id` (the provider's OAuth client identifier) and a non-null binary `credential` containing a version-one nonce followed by an AES-256-GCM authenticated ciphertext of the refresh token. Bind ciphertext to the client identifier. No access token, client secret or plaintext refresh credential is persisted.
- Generate a random encryption key in the operating system credential store for each OAuth client. Never write the key beside the database or fall back to plaintext. A missing or unavailable key for existing data is a recoverable storage failure.
- One row per configured OAuth client, atomically replaced after authorization and refresh. Delete the row on explicit sign-out or definitive provider revocation. Retain it on transient errors. Screen entry attempts restoration before showing sign-in.
- Future settings, profiles and credentials receive their own schema migrations and lifecycle rules. No unrelated user information is collected in the MVP.

## Covers

- `apps/native/build.rs`

- `apps/native/src/device_store.rs`
- `apps/native/src/device_store/key.rs`
- `apps/native/migrations/`
- `apps/native/src/youtube.rs`
