# T-061: shelves

- Goal: G3
- Agent: shelves implementation
- Oracle: Exercise on TV emulator then Shield via Elgato
- Attempts: 2/3
- Depends on: none
- Children: none

## Objective

Make Library match Home motion, hide previous labels and preserve final art and clipped continuation.

## Done when

- [x] Make Library match Home motion, hide previous labels and preserve final art and clipped continuation
- [x] Applicable regression checks and docs are current

## Notes / evidence

## Questions

## Attempt log

- 2026-12-12 attempt 1 (implementation sub-agent): Library aligns the focused row top to the viewport (no 48 dp allowance for the preceding title and year), reusing Home's settleScroll, 190 ms row_settle and browseEase. RowAnchor/replaysSettle replay the settle only on travel to another row of the same attached grid; Left/Right, layout passes, column changes, entry and replacement keep or snap. settleScroll now leaves a running settle untouched when the position is unchanged. Trailing reserve already lets the final row reach the top whole; the next row shows clipped below when the viewport exceeds one row pitch. BrowseShelvesTest covers anchor and row-top rules. Pending: Gradle unit tests, emulator and Shield via Elgato (parent). Integration: docs/screens/tv-home.screen.md#library still says "leaving the preceding Library captions visible"; supersede that sentence (outside this write scope).

2026-12-12 attempt 2, Codex integration. On the Shield sh-rail4 through sh-rail7 exposed eviction of the leftmost visible image when focus reached the right edge. Use the actual viewport and a bounded leading and trailing overlap. Android tests pin both directions. Emulator last.png and Shield sh-continue4, sh-continue5, sh-new4 through sh-new7, sh-jfDown and sh-jfRight show whole focused art, a cut next card and consistent vertical position. See 5552816.

2026-12-12 closure. Independent Codex validation PASS on 54ebba8..dc353c3. Android and workspace checks, evidence, test limits and cleanup in handoff/2026-12-12-vision-collections.md.
