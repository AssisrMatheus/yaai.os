---
description: Keep the YouTube OAuth client secret off the television using a paired household service.
tags: [adr, tv, youtube]
status: superseded
---

# Exchange YouTube grants on a paired host

Superseded for TV builds by [[adr/0023-private-tv-registration.adr]]. On 2026-12-12 the Shield implementation adopted a stateless household token exchange for [[specs/youtube-source.spec]]. Google rejected refresh without a client secret. A trusted host supplies that value only when forwarding a device poll or refresh to Google. The TV owns the profile grant and initiates all account actions.

## Considered options

The desktop handoff needs an attached debugger on every process restart. Shipping the secret in the APK or saving it on the TV contradicts [[specs/device-store.spec]]. Storing all viewer grants on the host would create a second profile database.

## Consequences

Pair once through a trusted installation channel using dedicated mutual TLS certificates. The host must be available for grant exchange. Streaming, discovery and account operations continue directly between the TV and providers. Retain valid grants during outages. Use the server runtime’s maintained HTTPS implementation for this narrow transport boundary. Keep credential lifecycle, provider semantics and all UI state in Rust and the native TV adapter.
