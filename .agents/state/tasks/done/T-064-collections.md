# T-064: collections

- Goal: G3
- Agent: collections implementation
- Oracle: Exercise on TV emulator then Shield via Elgato
- Attempts: 2/3
- Depends on: none
- Children: none

## Objective

Preview collections on focus, abort stale loads and restore sidebar on Back without layout shift.

## Done when

- [x] Preview collections on focus, abort stale loads and restore sidebar on Back without layout shift
- [x] Applicable regression checks and docs are current

## Notes / evidence

## Questions

## Attempt log

2026-12-12 attempt 1, Codex. Preserve the sidebar, coalesce focus and cancel in-flight account reads. Emulator delayed OK and stale result passed. Independent check failed on Home changing the vertical anchor and potential double request on account restore.

2026-12-12 attempt 2, Codex. Mount before the first read. Share the status slot with the first real heading. Add pointer departure cancellation. Rechecked hover, cancellation, list y, early OK, stale reply, success and Back on Android TV 36. Compare first, pending, waiting and preview in work/vision/t64. Claude independently rechecked the fix. Shield sh-youtubeFinal, sh-subFinal, sh-subGo and sh-subBack verify the same list and grid on real feeds. See 5552816.

2026-12-12 closure. Independent Codex validation PASS on 54ebba8..dc353c3. Android and workspace checks, evidence, test limits and cleanup in handoff/2026-12-12-vision-collections.md.
