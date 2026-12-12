# T-032: Jellyfin discovery collections

- Goal: G3
- Agent: Antigravity
- Oracle: cargo test --offline -p yaai-jellyfin-source and scoped Clippy
- Attempts: 0/3
- Depends on: none
- Children: none

## Objective

Expose public Jellyfin client calls recent_video(cursor), watched(cursor), music(cursor), with the same cursor, auth and result types as recent(cursor). Keep recent intact. Recent video should contain recently added playable movies and episodes. Watched should contain watched movies and episodes sorted by recent playback. Music should contain recently added audio tracks. Consult vendor/jellyfin, limit exact route/query tests to fixtures and offline transport. Preserve identity metadata, safe paging and origin rules.

## Done when

- [ ] Typed API with tests, private identity, no network.
- [ ] Spec updated, offline oracle clean, self-review complete.

## Notes / evidence

May write packages/jellyfin-source/src/{catalogue,lib}.rs, docs/specs/jellyfin-source.spec.md and this task log only. No other edits, network, credentials, browser, device or commits.
