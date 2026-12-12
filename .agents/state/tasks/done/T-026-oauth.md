# T-026: YouTube credential lifecycle

- Goal: G3
- Agent: Claude
- Oracle: design meets published auth constraints and works after a TV process restart
- Attempts: 1/3
- Depends on: none
- Children: none

## Objective

Assess a secure maintainable way of refreshing YouTube on Shield. Google device client refresh needs a client secret. Current debug FIFO hands a configuration to the account worker once. Can use existing authorized desktop and home server. No secrets may persist in the app, OS credential storage or logs. Evaluate broker vs host handoff. Include profile switching and loss of network.

## Done when

- [x] A concrete security boundary, trade-offs, minimal implementation recommendation and test oracle

## Notes / evidence

May write nothing. Repository documentation and source only. No private files, services, network, devices or browser.

## Questions

## Attempt log

### 2026-12-12 review, Claude Opus 5.5

Selected stateless grant exchange with paired mutual TLS, only public client identity on TV, profile-specific refresh grants permitted by the existing spec. Rejected device handoff as permanent path because a debugger is required after restart. ADR 0022. Oracle for T-003 includes cold start, offline recovery, no cross-profile data, rotation and wrong CA/device rejection. Parent reviewed both alternatives and accepted design.
