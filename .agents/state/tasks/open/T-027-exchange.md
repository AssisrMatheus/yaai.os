# T-027: Household grant exchange

- Goal: G3
- Agent: Claude
- Oracle: offline bun test apps/exchange, tsc --noEmit and scoped lint
- Attempts: 1/3
- Depends on: none
- Children: none

## Objective

Implement server in apps/exchange/main.ts using TypeScript and built-in node:https, no dependencies. Build with bun build apps/exchange/main.ts --target=node --outfile=<temp>.mjs, run on Node 20.19.4. Follow docs/specs/television-oauth.spec.md and ADR 0022. Parent owns device side, deployment, certificate management, indexes and other docs.

## Done when

- [ ] mTLS, narrow contract, bounds, redaction, non-leaking errors and deterministic regression tests. No live provider operations.
- [ ] Scoped checks, spec Covers and self-review

## Notes / evidence

May write apps/exchange/*.ts, apps/exchange/README.md, docs/specs/television-oauth.spec.md Covers only, and this log. No package files, shared configuration, credentials, network outside loopback, services, devices or browser.

## Questions

## Attempt log
