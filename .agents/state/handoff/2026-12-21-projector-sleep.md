# HY450 Max sleep timer

Turn the projector on and start Termux if SSH does not return. The signed update is in the projector’s Termux home. Reopen the installer with `ssh projector 'termux-open --view --content-type application/vnd.android.package-archive "$HOME/yaai-t162.apk"'` and select Update on the remote. The installer was behind the screensaver when the shutdown test ran. Compare the installed APK hash with work/t162/update.sha256.

T-162 accepted. Commits 63d342ec, 4080550c and 23848770 cover an outdated YouTube test, translated failure text and the timer. The owner wants the original Off and 1–10 hour menu. The app passes seconds to the firmware on Projector_20261201.110743. An SSH test of the same service reached Power off and mShuttingDown=true after its 15-second prompt. See work/t162/shutdown.log. No firmware changes or release.

To check the app after installation, choose two hours in yaai.os. Check `/system/bin/dumpsys activity services com.htc.closedialog/.TimeOffService` for recentCallingPackage=os.yaai.tv and `getprop task.offtime.haverun` for about 7200. Off should remove the service. The property alone can stay stale after cancellation.

Emulator stopped. Android checks, workspace tests, Clippy, typecheck, formatting and doc links passed. Full lint reports 175 existing findings in .claude/skills. Debug artifacts below threshold. No running jobs.
