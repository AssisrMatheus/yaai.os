# T-054: Vision on Linux and macOS

- Goal: G3
- Agent: Codex GPT-6.3 Astra
- Oracle: native Rust product and gallery, registry, tests, current docs
- Attempts: 1/3
- Depends on: none
- Children: none

## Objective

Replace Hearth and Orbit with vision. Preserve all functionality and expose shared theme roles to TV.

## Done when

- [x] Only Vision ships, both desktop targets use it and the real gallery works
- [x] Shared Rust typed theme supports glass and opaque presentation
- [x] Current registry, docs, fixtures, formatting, tests and lint agree

## Notes / evidence

Desktop and theme packages, manifests and their governed docs. No apps/tv. Parent owns deployment.

## Questions

None.

## Attempt log

Attempt 1. Owner explicitly retires both samples.
Job 8e47a56b-8a49-4cb7-8007-729345eeba50, Codex gpt-6.3-astra high.
Independent PASS on recheck at 5b4292c. Added missing clean37.log and Linux Glass, Opaque and Next captures at revision 37. All 72 cases exercised. macOS host unavailable.
