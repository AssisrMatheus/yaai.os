# T-050: Plex audio compatibility for a specific version

- Goal: G3
- Agent: Codex Astra
- Oracle: cargo test --offline -p yaai-plex-source, scoped all-target Clippy -D warnings, fmt, doc-links
- Attempts: 0/3
- Depends on: T-048
- Children: none

## Objective

Implement PlexServerClient::alternative_for_file(&self,item:&ItemKey, session:&str, delivery:Delivery, file:&str)->Result<String,PlexError>. file is DirectPlay.url (full direct URL). Resolve the exact part again from fresh metadata by full safe URL match to a first part. Use the true raw mediaIndex and require the decision to identify that exact Plex part by id. Keep existing alternative() and safeguards. Fail closed if absent or changed. No new deps.

## Done when

- [ ] Tests for reordered files, stale locator, incorrect returned part, valid alternate playlist and cleanup.
- [ ] Spec, oracle and self-review pass.

## Notes / evidence

May write packages/plex-source/src/, docs/specs/plex-source.spec.md and this task. Offline. No device, network, browser, commits, cleanup or other files.

## Questions

None.

## Attempt log
