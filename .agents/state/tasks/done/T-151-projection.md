# T-151 Projector controls

- Agent: main, Codex Astra
- Attempts: 1/3
- Depends on: none
- Children: none

## Done when

- Expose projector settings through accessible firmware screens only. HDMI alone cannot enable them.
- Verify visible rows and explain the HY450 Max correction path. Keep firmware copies outside Git.
- Test MagcubicOS, HDMI-only and absent destinations. Preserve calibration.

## Attempt log

2026-12-19 main Codex Astra. Inspected installed packages, live Android view hierarchy and decompiled firmware in work/t150. The inner screens are private. Use the exported settings tile and exclude touch sensor calibration.

### Validation 2026-12-19 Codex Astra attempt 1

PASS at b471fff8. Added separate HDMI app and passthrough cases after independent review. Android browse instrumentation passed on emulator-5554. See work/t150/hdmi.log, live.txt, HY450-Max.md and retention.log. All eight corner offsets matched before and after. MagcubicOS 1.0.23 and focus 5.41. No private screen or touch calibration shortcut. The Android TV emulator showed no projector row. Physical launcher navigation and reboot not checked. BP-UI-019, BP-I18N-001 and BP-TEST-007 reviewed. No open findings. bin/lint apps/tv, cargo test --locked -p yaai-i18n, pnpm format:check and bin/doc-links check passed. Full pnpm lint reported 175 existing findings in .claude/skills. target/debug 20389364 KiB retained.
