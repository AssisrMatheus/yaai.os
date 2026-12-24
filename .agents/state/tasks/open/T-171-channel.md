# T-171: Channel pages from Search

- Goal: G1
- Agent: main Codex
- Oracle: inspect both entry points, run source and TV tests and verify signed TV release.
- Attempts: 1/3
- Depends on: none
- Children: none

## Objective

Open the detailed channel page from Search and give each public channel playlist its own playable shelf.

## Done when

- [ ] Search retains its results and focus. Both paths use the same channel page and playlist rows.
- [ ] Only the selected channel supplies rows. Preserve uploads and verified controls. Check docs and regression tests.

## Notes / evidence

Scope is TV, YouTube source, screen and source docs, TV patch release. Logs in work/t171.

## Questions

None.

## Attempt log

1. Share channel data and UI, then load playlists independently.
