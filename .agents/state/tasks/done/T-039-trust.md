# T-039: Paired TLS transport dependency audit

- Goal: G3
- Agent: Antigravity Neon
- Oracle: compare cargo tree and TLS implementation to BP-DEPS-012 and television-oauth.spec
- Attempts: 1/3
- Depends on: T-027
- Children: none

## Objective

Find a minimal compliant remedy for cargo deny rejecting ring, webpki, untrusted and windows duplicate packages introduced by the exchange. No weakening dedicated CA trust, TLS server identity, mutual authentication, timeouts or redirects, no relaxing repo checks or changing invariants.

## Done when

- [x] Recommend concrete design with verified API names, risks and test oracle.

Read only. No writes, secrets, device, browser, network, commits or cleanup. Compare available cached dependencies and identify the least-maintenance option. Parent owns all implementation.

### Attempt 1

Antigravity Neon compared the cached trust stores and flagged Android system anchors in native-tls. Reuse the locked OpenSSL, Tokio and Hyper stack with dedicated CA replacement and mutual TLS. Use tokio-openssl for async I/O. Reject the second TLS backend without relaxing dependency policy.

### Validation 2026-12-12 OpenAI Codex attempt 1 PASS

9c3b2d1, inspected OpenSSL store replacement and IP verification. Cargo.lock sheds ring and duplicate Windows targets. bin/lint Cargo.lock packages/youtube-source and clean checkout pnpm lint passed. Independent T-040 oracle, APK build and signed cold start pass. Shared debug 20802588 KiB retained.
