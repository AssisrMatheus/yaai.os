# T-117: TV update settings

- Goal: G3
- Agent: Codex main
- Oracle: Fresh TV Settings offers manual check and GitHub QR setup without ADB, with verified installer retained
- Attempts: 1/3
- Depends on: none
- Children: none

## Objective

Allow private update setup without Android shell access.

## Done when

- [x] Always show manual check, report results and support QR setup without an existing credential.
- [x] Preserve verified release installation and run relevant tests.

## Notes / evidence

See work/t117.

## Questions

None.

## Attempt log

Attempt 1 started after checking the previous updater and private release.

### Validation 2026-12-13, OpenAI GPT-6, attempt 1, PASS

Independent review against 7e5d71f confirmed the Settings row, phone QR, denial and key rotation, encrypted request and preserved installer. Owner selected local HTTP and htmx. The final browser entry fixed both Knip findings (BP-DEPS-007) and the explicit htmx configuration fixed BP-TS-057. Scoped lint passed. The remaining 175 findings are outside the change. Accepted at 18f5550 and published 2909dd4.

The Android TV emulator served the mobile browser through emulator redirection. Tested an invalid credential only. No physical projector test. Logs in work/t117 include http-test, phone-tests, scoped2, lint2 and publish. Private debug outputs measured 21,217,060 KiB, inspected dry run and cleaned dev only to 0 KiB before hooks rebuilt helpers.
