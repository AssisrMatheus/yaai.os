# T-128: Deploy the astronomy update to Shield and push main

- Goal: G3
- Agent: main
- Oracle: Compare remote main and HEAD, installed APK and local SHA-256, foreground app and HDMI capture.
- Attempts: 1/3
- Depends on: T-127
- Children: none

## Objective

Deploy the signed build in place. Push main without publishing a new release.

## Done when

- [x] Remote main includes the TV fix.
- [x] Shield runs the verified APK and shows the profile picker with an astronomy background.

## Notes / evidence

Deployment and Git only. See work/t128 and docs/tooling/tv-release.tool.md.

## Questions

None.

## Attempt log

2026-12-16 Codex main. Pushed 23e37431 and verified remote main. Local bin/tv-release --json succeeded. Shield sif signing certificate matched. adb install -r succeeded. Installed SHA-256 ac89ec8b4e8c69a7bb1c1e7c43bd34ef186f064c0e4a2389370e526aebdd3dfe matches the signed build. Cold start OK. HDMI shows viewer selection over NASA. No viewer chosen. Version stays 0.1.6. Private debug target 20,707,780 KiB retained.
Independent Codex validation PASS. Confirmed main, signatures, checksums, installation, cold start and HDMI evidence.
