# T-059: Vision navigation

- Goal: G3
- Agent: navigation implementer
- Oracle: TV unit tests and interaction review against the assignment
- Attempts: 2/3
- Depends on: none
- Children: none

## Objective

Vision navigation per assignment in mailbox.

## Done when

- [x] All assigned interactions meet mailbox criteria
- [x] Applicable regression checks and docs are current

## Notes / evidence

- Write scope and exclusions:
- Governing references:
- Evidence and artifact locations:

## Questions

Append dated questions, options, recommendations and answers.

## Attempt log

Append attempts, validations, escalations and closure per docs/agents.md.

2026-12-12 implementation 1 recovered partial navigation, grid, playback and paging work from the interrupted session. Review found shelf loss after sidebar collapse, stale focus after provider arrivals and nested Back skipping the parent.

2026-12-12 implementation 2 Codex Astra. Preserve grouping through resize, match shelf and video on updates, keep focus on the featured action, unwind nested navigation and time out idle timeline focus. Owner updated the order to Search, Queue, Home, YouTube, Library, Apps, Settings. Removed duplicate YouTube menu entry. Verify with cargo test -p yaai-tv, Android unit tests, lint and household assembly, and physical Shield navigation. See work/vision/integration67.log and captures through movies2_67.png for preliminary evidence.

2026-12-12 PASS and closed by Codex. Independent reviewer passed attempt 2 by tracing retention of selected shelf, video and feature action on late arrivals. Physical grid75.png exposed an offset after a cancelled transition. 8bbb98c separated the animations. grid76.png shows the full-width result. See viewer75.png, cta70.png and navbar70.png. The exact late provider ordering was not forced on hardware.
