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

- [x] Private stable release and main include the pending commits.
- [x] Shield runs the published signed build.

## Notes / evidence

Main owns release metadata, publishing and Shield. See work/t126.

## Questions

None.

## Attempt log

1. Started on clean main at 278557ef, 14 commits ahead. Shield sif runs 0.1.5.

### Validation 2026-12-14, Codex Astra, attempt 1, PASS

Independent check confirmed main and tag at 335e162a with all 14 pending commits. The publisher ran Android tests and verified both ARM libraries, signer and GitHub digest. Shield install succeeded. Installed version 0.1.6 (1006), foreground HomeActivity, HDMI viewer picker. SHA-256 f3608c9eab0609f7bff6235f685dba3f702a8f760857103e3fbe98d1e0b9c2d9 matched local and installed APK. Release metadata review, diff and doc links passed. Private debug output 20,707,780 KiB retained below threshold.
