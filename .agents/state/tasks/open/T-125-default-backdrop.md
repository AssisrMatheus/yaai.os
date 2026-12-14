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

- [ ] No backdrop switch or preference gate. The idle timer remains independent.
- [ ] Home shows NASA by default, with featured media still taking priority.

## Notes / evidence

Main owns TV shell, TV messages and screen docs.

## Questions

None.

## Attempt log

1. Remove the switch, old art and setup loader, then check Home and Settings.
