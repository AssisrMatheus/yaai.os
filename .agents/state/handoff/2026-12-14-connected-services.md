# Connected services

T-120 a540fd4 uses the original landscape art for Vision setup. T-121 a213f31 adds per-viewer connections and TV source management in Settings. See work/t120 and work/t121 for emulator evidence. TV and translation tests, Android builds, browse and streams, formatting, staged lint and docs passed. Full lint still flags unrelated Emil scripts.

The shared emulator lost its profile and TV setup during T-119. No backup found. The current debug build is installed and unconfigured. Use a disposable AVD for clean launches. The temporary M3U source was deleted. No live account enrollment, hardware or pointer shape checks. No running jobs. No release or push. Resume T-099 when projector access is available.
