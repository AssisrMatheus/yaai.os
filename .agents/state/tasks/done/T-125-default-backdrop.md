# T-125: Replace the app background

- Goal: NASA is the default app background.
- Agent: main
- Oracle: TV build, emulator Home and Settings with idle timer Off
- Attempts: 1/3
- Depends on: T-124
- Children: none

## Objective

Replace the setup landscape with the dim NASA rotation without a preference.

## Done when

- [x] No backdrop switch or preference gate. The idle timer remains independent.
- [x] Home shows NASA by default, with featured media still taking priority.

## Notes / evidence

Main owns TV shell, TV messages and screen docs.

## Questions

None.

## Attempt log

1. Remove the switch, old art and setup loader, then check Home and Settings.

Independent Codex Astra validation 2026-12-14 PASS at 415ea575. Home and Settings captures in work/default-{home,settings}.png show automatic NASA and timer Off without a switch. Mouse Preview and remote Back worked. Featured artwork priority checked by inspection. Android build, 185 unit tests, lintDebug, screensaver instrumentation, ICU tests, Clippy, formatting and doc links passed. Self-review found no open issues. Private debug target 20,707,776 KiB below cleanup threshold.
