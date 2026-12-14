---
description: Narrow mutual TLS exchange for the Shield device grant.
tags: [specs, tv, youtube]
---

# Television OAuth exchange

Legacy service for earlier builds. Current TV clients use [[adr/0023-private-tv-registration.adr]].

## Rules

### Pairing

Follow [[adr/0022-television-oauth.adr]]. Provision a dedicated private certificate authority per installation over an already authenticated channel. The TV receives only its client identity, the CA certificate, HTTPS origin and public OAuth client ID. The server receives only its server identity, the CA certificate and Google client configuration. Keep the CA signing key offline. Restrict local files to their owners. Never log any credential, body, private address, account or code. Removing the pairing disables future exchange.

### Endpoint

Run a private, stateless HTTPS listener on the configured LAN address with mutual TLS and a dedicated client trust root. Load a single private JSON configuration file named by the first argument, with string fields `host`, `cert`, `key`, `ca`, `clientId`, `clientSecret` and numeric `port`. Certificate and key fields contain PEM data. Reject unauthorized connections before processing requests. Bound sockets, request time and concurrent work.

Accept only POST /token, application/json up to 16 KiB. Require exactly two string fields, `client_id` matching configuration and either `refresh_token` or `device_code`. Reject empty, padded or control-bearing values. Reject duplicate top-level keys in requests and upstream replies, including escaped aliases. An ambiguous error must never revoke a grant. Send a fixed HTTPS form to Google's token endpoint using the configured secret, identifier and the corresponding grant type from [[specs/youtube-source.spec]]. No redirects, no caller-controlled destination, headers or grants. Bound the upstream reply to 64 KiB and 12 seconds. Return only the successful OAuth token fields or a stable provider error code at the corresponding status. Use no-store. Unavailable or malformed exchanges return a generic failure. Never keep account data between requests.

### Device

Require TLS 1.3. Replace the entire OpenSSL certificate store before connecting. Use one 15-second deadline for DNS, TCP, handshake, request and body, and limit the response to 64 KiB. Use a fresh HTTP/1.1 connection per operation.

The TV uses a dedicated client with only the paired trust root, verifies the server name, disables redirects and proxies, and authenticates with the installation certificate. Only the two exchange operations use it. Keep grants in [[specs/profile-store.spec]] by viewer and client. Never send an account access token to the listener. Retain grants on transient failure. Only definitive revocation or explicit disconnect removes them.

A legacy TV can import the dedicated client pairing through the system document picker. Accept only a local user selection and at most 64 KiB. Validate the HTTPS origin and certificate material with the same client constructor before atomic installation. Never replace an existing pairing from this screen.

## Covers

- `apps/exchange/`
- `apps/tv/src/youtube.rs`
- `packages/youtube-source/src/android/`
