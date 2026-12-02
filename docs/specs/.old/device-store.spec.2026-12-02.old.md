---
description: Persistent device data and protected account authorization.
tags: [specs, data, security, old]
superseded_by: '[[specs/device-store.spec#Authorization]]'
commit: pending
---

# Device store: Authorization

- The `youtube_authorization` table has a text primary key `client_id` (the provider's OAuth client identifier) and a non-null binary `credential` containing a version-one nonce followed by an AES-256-GCM authenticated ciphertext of the refresh token. Bind ciphertext to the client identifier. No access token, client secret or plaintext refresh credential is persisted.
- Generate a random encryption key in the operating system credential store for each OAuth client. Never write the key beside the database or fall back to plaintext. A missing or unavailable key for existing data is a recoverable storage failure.
