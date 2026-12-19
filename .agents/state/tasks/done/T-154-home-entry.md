# T-154: Stable Home entry

- Goal: G1
- Agent: Codex main
- Oracle: gradle -p apps/tv testDebugUnitTest assembleHousehold and Shield Library → Back with Recently added first
- Attempts: 1/3
- Depends on: none
- Children: none

## Objective

Keep Home on the ordered lead when channel groups arrive first.

## Done when

- [x] Library → Back features Recently added on the Shield without another Back.
- [x] Automatic entry follows the ordered lead. Explicit selection survives later results. Empty or failed feeds allow channels.
- [x] TV regression tests and doc links pass.

## Notes / evidence

HomeActivity, SearchPage, tests, TV Home doc and changeset only. See work/t154.

## Questions

None.

## Attempt log

2026-12-19 Codex attempt 1 on 8019a23e. Right, OK from Home then Back after two seconds showed Brasil even six seconds later. Back again showed Recently added.

Both regression tests failed with unconditional presentation. After the fix, gradle -p apps/tv testDebugUnitTest assembleHousehold passed (230 tests). Installed on Shield. Cold open and two Library returns led with Recently added. Down twice kept Continue watching focused after six seconds. Back twice then OK listed Recently added first. Evidence in work/t154 (old, new, repeat, menu and cold).

2026-12-19 independent Codex Astra validation PASS on the diff from 8019a23e. Checked captures, fallback and focus paths, reran Android tests and doc links. Accepted as cfa89452. Self-review BP-STATE-023 through 025, BP-TEST-005 and BP-NAV-007 found no open issues. TV lint, formatting, doc links and TV Rust tests passed (146 passed, one ignored). Full lint reported 175 vendored skill findings. Debug retained at 20387828 KiB.
