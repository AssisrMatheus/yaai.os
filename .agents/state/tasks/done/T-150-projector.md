# T-150 HY450 Max Home and Settings

- Agent: main, Codex Astra
- Attempts: 1/3
- Depends on: none
- Children: none

## Done when

- Android resolves Home to yaai.os on the projector with stock controls intact.
- Device settings and a held navbar cog open native Settings. A tap opens viewer Settings.
- Check the APK signature, emulator gestures and projector installation.

## Notes / evidence

TV Home and Settings screens, Android adapter and instrumented tests. See work/t150.

## Attempt log

2026-12-19 main Codex Astra. Termux found no general Settings handler. Owner confirmed the explicit TV drawer and selected Home through Android's chooser. Use the same explicit intent on this firmware and Android button gestures.

### Validation 2026-12-19 Codex Astra attempt 1

PASS for ec4f1ae8 with the integrated household APK. Gradle assembleHousehold assembleDebug assembleDebugAndroidTest succeeded. Android TV 36 x86_64 emulator Guest, Right six times, hold OK, Back, tap OK, Device settings. Native drawer, viewer preferences and native drawer respectively. Mouse hold and click passed. Cursor image not captured. Termux file sharing failed at staging, then the Android documents provider passed the signed APK to the installer. Projector installed hash matches work/t150/update.sha256 and installed.log. Android Home launched yaai.os and stock controls remained enabled. Reboot and physical gestures unverified. BP-STATE-003, BP-UI-019, BP-NAV-012 and BP-TEST-007 reviewed. No open findings. Debug outputs below threshold.
