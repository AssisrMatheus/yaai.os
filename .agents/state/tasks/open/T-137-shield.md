# T-137 TV 0.1.9 on Shield

- Goal: G1
- Agent: main Codex
- Attempts: 1/3
- Depends on: T-136
- Children: none

## Objective

Commit to main, test, push, release the signed TV update and install on Shield sif. The owner requested release to the existing upstream. GitHub is public. Compare the packaged registration byte for byte with the already published 0.1.8 APK before distribution.

## Done when

- [ ] TV-only patch, local tests and signed universal release pass.
- [ ] Main pushed, CI passes, public GitHub tag and APK match the verified build.
- [ ] Shield updates in place, installed APK matches, launch and HDMI Preview checked.

## Attempt log

Preflight verified the Shield runs the same 0.1.8 digest as GitHub. Changesets plans only TV 0.1.9. Logs in work/t137.
