# T-126: Publish TV 0.1.6 and update Shield

- Goal: G3
- Agent: main
- Oracle: Verified release digest, main and tag, installed Shield version and foreground app
- Attempts: 1/3
- Depends on: T-125
- Children: none

## Objective

Push all pending work to main, publish the signed TV release and install that APK on Shield.

## Done when

- [ ] Private stable release and main include the pending commits.
- [ ] Shield runs the published signed build.

## Notes / evidence

Main owns release metadata, publishing and Shield. See work/t126.

## Questions

None.

## Attempt log

1. Started on clean main at 278557ef, 14 commits ahead. Shield sif runs 0.1.5.
