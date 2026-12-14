# TV pairing and local remote

No owner decision pending. T-112 through T-115 accepted in 24c96e2 and 9a56ba2. Installed the matching signed household build over 0.1.1 on Shield and left Connected services open. LAN remote off. No device jobs remain.

Shield Guest showed real YouTube, Twitch and Plex challenges. HDMI QR decoding verified all three routes. Back cancelled. No live grant was approved or disconnected. Jellyfin used a loopback Quick Connect fixture on Shield. ADB reverse removed. The TV 36 emulator showed the initial installation prompt and no file handler. It was stopped. A new TV still needs the trusted installation pairing for YouTube. See the TV README.

Wrong TLS key failed on Shield. An authenticated key moved focus, the requested settings intent opened Developer options after Android’s chooser and install opened the local file picker. Cancelled before installation. Verified port closed after disable. No global keys, arbitrary shell or privileged ADB replacement. HY450 Max firmware untested.

Gradle assembleHousehold, assembleDebug and testDebugUnitTest passed, 174 Android tests. Rust workspace 672 passed, three ignored. Clippy with warnings denied, formatting, doc-links, pnpm typecheck and 33 workspace tests passed. pnpm lint retains 175 findings in unrelated local Emil scripts. Local logs in work/t114. Self-review and independent review fixed stale results before grant persistence (BP-RUST-092), pending enable on pause and row refresh (BP-STATE-013). No schema change. Metadata confirms private target. Kept 20,405,264 KiB of debug output.

Next check real account approval on a newly provisioned TV when available. T-099 still awaits projector access.
