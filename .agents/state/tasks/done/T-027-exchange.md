# T-027: Household grant exchange

- Goal: G3
- Agent: Claude
- Oracle: offline bun test apps/exchange, tsc --noEmit and scoped lint
- Attempts: 2/3
- Depends on: none
- Children: none

## Objective

Implement server in apps/exchange/main.ts using TypeScript and built-in node:https, no dependencies. Build with bun build apps/exchange/main.ts --target=node --outfile=<temp>.mjs, run on Node 20.19.4. Follow docs/specs/television-oauth.spec.md and ADR 0022. Parent owns device side, deployment, certificate management, indexes and other docs.

## Done when

- [x] mTLS, narrow contract, bounds, redaction, non-leaking errors and deterministic regression tests. No live provider operations.
- [x] Scoped checks, spec Covers and self-review

## Notes / evidence

May write apps/exchange/*.ts, apps/exchange/README.md, docs/specs/television-oauth.spec.md Covers only, and this log. No package files, shared configuration, credentials, network outside loopback, services, devices or browser.

## Questions

## Attempt log

- 2026-12-12 attempt 1 (Claude): apps/exchange/{main,config,contract,upstream,server,log,test-pki}.ts, contract.test.ts, server.test.ts, README.md (routing and error contract); spec Covers adds `apps/exchange/`. Checks: bun test ./apps/exchange/ 55 pass, tsc --noEmit 0, bin/lint 0 findings, oxfmt clean, bin/doc-links check 0. Bundle built with bun build --target=node and smoke-run on Node 24.22.2 over loopback (400, 404, no-cert refused, shared config refused). Not run on Node 20.19.4: not installed and no network. Log floor fixed at info because EXCHANGE_LOG needs a .env.example and turbo entry outside the write paths. Listener request and handshake timeouts rely on Node options and are not exercised by tests.

### Validation 2026-12-12 Codex GPT-6.3 Astra attempt 1 FAIL

55 tests and scoped checks passed. Duplicate request keys and repeated error codes could collapse, potentially triggering false revocation. Also noted late poll success in the parent client.

### Attempt 2, parent

Compare structural member count against decoded top-level keys. Raw and escaped duplicate request and reply fields rejected. 61 tests pass, scoped lint and tsc clean. Device poll now checks volatile generation after network before saving. Real Node 20.19.4 verified for initial bundle.

### Validation 2026-12-12 Claude Opus 5.5 attempt 2 PASS

1697f18 and c3e2975. 61 tests, tsc, scoped lint, bundle, 26 TV tests passed. Duplicate fields rejected and late results checked before save. Remaining advisory: explicit timeout tests and narrow final save/cancellation race. Parent ran final bundle on server Node 20.19.4, verified client rejection and provider refresh, enabled user service. Debug outputs 3,921,996 KiB below threshold. Accepted.
