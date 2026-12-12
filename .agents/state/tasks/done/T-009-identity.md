# T-009: identity

- Goal: G3
- Agent: identity worker
- Oracle: cargo test and clippy for owned package, inspect real implementation and deterministic edge tests
- Attempts: 1/3
- Depends on: none
- Children: none

## Objective

Conservative Plex and Jellyfin reconciliation by scoped external IDs, kind, episode, edition and version. Preserve all source choices and avoid false merges. Test ambiguity and stable ordering. Own packages/services/src/identity.rs, its module export and docs/specs/identity.spec.md.

## Done when

- [x] Objective covered by deterministic tests and governing spec
- [x] Scoped checks and self-review pass

## Notes / evidence

Parent T-003 owns workspace registration, lockfile, spec index, live checks and integration. Follow docs/architecture/layers.md. No hardware, server, credentials or browser access.

## Questions

None pending.

## Attempt log

2026-12-12 attempt 1, identity worker, OpenAI GPT-6. Specify matching, implement a pure service for requested pages, test grouping and run scoped gates. Evaluate the entire batch because first-match grouping can silently bridge conflicting identifiers. Preserve source order for the picker.

Changed `docs/specs/identity.spec.md`, `packages/services/src/identity.rs`, its export in `packages/services/src/lib.rs` and this log. The bounded batch operation `identity::reconcile(&[Candidate])` returns ordered groups of borrowed choices. Validate item-level IDs and compare every pair in a linked set so missing data cannot bridge conflicting titles. No new dependencies.

All final checks exited 0 after fixing initial Clippy warnings about rustdoc markup, optional references and test variable names.

- `cargo fmt -p yaai-services -- --check`, `cargo check -p yaai-services --all-targets`, `cargo clippy -p yaai-services --all-targets -- -D warnings`, `RUSTDOCFLAGS="-D warnings" cargo doc -p yaai-services --no-deps --document-private-items`
- `cargo test -p yaai-services` passed 21 tests, none ignored. Eight identity tests in the new module cover namespace collisions, malformed IDs, edition/version/year distinctions, episode ranges, repeated sources, ordering and all permutations of a three-item ambiguity.
- `pnpm exec oxfmt --check docs/specs/identity.spec.md`, `bin/doc-links check docs/specs/identity.spec.md packages/services`, `bin/doc-links check docs/`, `git diff --check -- packages/services`

Self-review in changes mode against rust, rust-errors, rust-ownership, module-design, layers, data-boundaries, testing and code-organization. Checked BP-RUST-001/002/004/017/031/059/062/064/075/076, BP-MOD-002/003/006/011, BP-LAYER-002, BP-DATA-002/013/014/015/021/034, BP-TEST-001/002/006/007/013/022 and BP-ORG-004. No open findings.

Ready for independent validation. T-003 owns integration. Current source rows omit external IDs and edition/version labels. The upstream Moonfin Plex mapper uses Guid with includeGuids, Jellyfin BaseItemDto carries ProviderIds and IndexNumberEnd. Supply per-item evidence from adapters when available and retain separate choices otherwise.

### Validation 2026-12-12, Codex Astra, PASS

Eight reconciliation tests including all six ambiguous permutations, 21 service tests total. Independent scoped Cargo tests and Clippy passed. No blocking scoped findings. Live integration belongs to T-003. Shared cleanup at idle boundary, target/debug 2848708 KiB retained.
