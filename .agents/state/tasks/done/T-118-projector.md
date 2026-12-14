# T-118: Projector sign-in and remote access

- Goal: G3
- Agent: Codex main
- Oracle: Fresh TV reaches Google device code without files. Command client reports Android capabilities without opening settings.
- Attempts: 2/3
- Depends on: none
- Children: none

## Objective

Remove file selection and Developer options shortcut. Keep privileged operations with Android.

## Done when

- [x] Validate sign-in on a fresh TV and authenticated LAN commands.
- [x] Document native Settings installation limits and publish.

## Notes / evidence

work/t118. The projector accepted launch and intent commands but reported failure.

## Questions

None.

## Attempt log

Attempt 1. Owner rejected household provisioning and explicitly authorized direct registration in private builds. Removed enrollment work and stopped the staging listener. Added a 1–10 hour full shutdown request.

### Validation 2026-12-14, attempt 1, FAIL

Functional checks passed. Publication evidence and the remote documentation were incomplete.

Attempt 2. Fixed the response reader and documented native Settings limits in 9d2595a. Published d4da2cd privately with the local publisher. See work/t118/publish.

### Validation 2026-12-14, attempt 2, PASS

Independent review of a8945fb..d4da2cd confirmed the prior functional checks, full response example, firmware limitation and matching private release digest. No live Google approval or physical power off. Full lint findings confined to 175 unrelated Emil script diagnostics. Shared dev artifacts 18,971,140 KiB below the cleanup threshold, kept warm.
