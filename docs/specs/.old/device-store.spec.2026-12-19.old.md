---
description: Persistent device data and protected account authorization.
tags: [specs, data, security, old]
superseded_by: '[[specs/device-store.spec#Authorization]]'
commit: bc67cc2c
---

# Device store: Authorization

- The `youtube_authorization` table has a text primary key `client_id` (the provider's OAuth client identifier) and a non-empty text `credential` containing the refresh token directly. Session credentials are local device data, not user passwords. Do not use the operating system credential store or persist access tokens or client secrets.
