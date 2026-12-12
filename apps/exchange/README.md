# Household grant exchange

A private mutual TLS listener that adds the YouTube OAuth client secret to the TV's device-code polls and
refresh-token exchanges. Spec: [television OAuth](../../docs/specs/television-oauth.spec.md). Decision: [ADR 0022](../../docs/adr/0022-television-oauth.adr.md).

## Build and run

```sh
bun build apps/exchange/main.ts --target=node --outfile=<dir>/exchange.mjs
node <dir>/exchange.mjs <config.json>     # Node 20.19.4 or newer
```

The configuration file must be readable by its owner only and hold exactly these fields:

| Field          | Type   | Content                                                      |
| -------------- | ------ | ------------------------------------------------------------ |
| `host`         | string | LAN address to bind                                          |
| `port`         | number | TCP port, 1 to 65535                                         |
| `cert`         | string | Server certificate chain, PEM                                |
| `key`          | string | Server private key, PEM                                      |
| `ca`           | string | Installation CA certificate, PEM; the only client trust root |
| `clientId`     | string | Public OAuth client ID                                       |
| `clientSecret` | string | OAuth client secret                                          |

A missing, shared, oversized or malformed file stops the process with exit status 1 and a `configuration rejected`
record naming the reason (`unreadable`, `permissions`, `too_large`, `malformed`).

## Transport

- TLS 1.3 only. The client must present a certificate issued by `ca`; any other peer fails the handshake and no request
  is read.
- Handshake 5 s, headers 5 s, whole request 10 s, idle socket 20 s, keep-alive 5 s.
- At most 32 connections, 32 headers, 8 KiB of headers, and 4 exchanges in progress.

## Route

Only `POST /token` exists. The path must match exactly, with no query.

Request: `Content-Type: application/json` (optionally `; charset=utf-8`), at most 16 KiB of UTF-8, with exactly two
string fields:

```json
{ "client_id": "<configured clientId>", "refresh_token": "<grant>" }
{ "client_id": "<configured clientId>", "device_code": "<device code>" }
```

Values must be non-empty, at most 8192 characters, unpadded and free of control characters.

The listener then posts one fixed form to `https://oauth2.googleapis.com/token` with `client_id`, `client_secret`, the
credential and `grant_type` (`refresh_token` or `urn:ietf:params:oauth:grant-type:device_code`). It never follows
redirects, always verifies Google's certificate, reads at most 64 KiB and gives up after 12 s.

## Replies

Every reply is JSON with `Cache-Control: no-store`, `Pragma: no-cache` and `X-Content-Type-Options: nosniff`.

| Status             | Body                                 | When                                                                   |
| ------------------ | ------------------------------------ | ---------------------------------------------------------------------- |
| 200                | token fields, see below              | Google issued a token                                                  |
| 400, 401, 403, 428 | `{"error":"<provider code>"}`        | Google refused with a forwarded code, at Google's status               |
| 400                | `{"error":"invalid_request"}`        | Body is not exactly the two valid fields, or the client ID differs     |
| 404                | `{"error":"not_found"}`              | Any path other than `/token`                                           |
| 405                | `{"error":"method_not_allowed"}`     | Any method other than POST; sends `Allow: POST`                        |
| 413                | `{"error":"request_too_large"}`      | Body over 16 KiB; closes the connection                                |
| 415                | `{"error":"unsupported_media_type"}` | Content type other than JSON                                           |
| 502                | `{"error":"exchange_unavailable"}`   | Google unreachable, timed out, oversized, malformed or any other error |
| 503                | `{"error":"exchange_busy"}`          | Four exchanges already in progress                                     |

A 200 body holds `access_token` and `expires_in` (seconds, 1 to 86400), plus `refresh_token`, `scope` and `token_type`
when Google returns them. All other provider fields are dropped.

Forwarded provider codes: for `refresh_token`, `invalid_grant`; for `device_code`, `authorization_pending`, `slow_down`,
`access_denied`, `expired_token` and `invalid_grant`. Every other provider error, including `invalid_client`, becomes
the 502 reply.

## Logs

One line per record on stderr at `info` and above: start, stop, each request's outcome, status, elapsed time and a
random request ID, and the reason a provider exchange failed. Records never contain credentials, bodies, addresses,
accounts or codes.

## Tests

```sh
bun test ./apps/exchange/
```

The tests generate throwaway certificate authorities with `openssl` and skip when it is missing. They use loopback
only and never contact Google.
