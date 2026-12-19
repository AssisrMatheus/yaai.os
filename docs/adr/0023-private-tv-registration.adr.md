---
description: Direct device authorization in the private TV APK.
tags: [adr, tv, youtube]
status: accepted
---

# Authorize directly on private TVs

On 2026-12-13 the owner approved packaging the existing limited-input registration in the private APK for direct Google sign-in, polling and refresh. This supersedes [[adr/0022-television-oauth.adr]] for TV builds.

## Considered options

The household exchange prevented extraction of the registration but required a separate service and device enrollment.

## Consequences

Anyone with the APK can recover the registration. Restrict distribution to the private household and rotate the registration if disclosed. This exception applies only to the two registration values. Never include viewer credentials, pairing keys or the host configuration. Keep secrets out of Git (`BP-SEC-001`) and logs; owner decision 2026-12-19 permits persisting runtime-discovered or user-supplied YouTube OAuth client credentials in the owner-only local SQLite store. See [[specs/youtube-source.spec#Device authorization]].
