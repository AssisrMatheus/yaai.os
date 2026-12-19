# Native app

Build with `pnpm --filter @yaai/native build` and run `target/release/yaai-native` on macOS or Linux (X11 or Wayland). Distribute it with the sibling `playback/` directory. Opening the app without arguments starts the YouTube MVP described below in Glass mode. Use `--opaque` for solid panels. Launch the sample library with `--theme vision`; its arrow keys move, Enter activates and Escape returns to the theme menu. The menu provides the Glass and Opaque modes. From a title, Right enters the language setting.

Use `--gallery` for component cases. Use `--disable <bundle-id>` or `--enable <bundle-id>` to change availability in argument order. The launcher reports an error if Vision is disabled. Set `YAAI_BENCH_TRACE=1` to report cumulative GPUI render counts.

## Dusk shader inspector

Run `cargo run --release -p yaai-native --example dusk` for full-speed playback. The inspector has no app route. Measure with the window focused. The counter tracks frames submitted for presentation, and GPUI slows updates in an inactive window. Disable Master speed to pause. With Regenerate focused, Left and Right replay adjacent seeds.

## YouTube proof of concept

By default, the desktop app retrieves YouTube TV's OAuth client credentials at runtime from YouTube's TV web app and persists them in the local owner-only SQLite store (`device.sqlite3`) alongside an in-memory cache. To use your own Google Cloud OAuth client instead, enable YouTube Data API v3 in your Google Cloud project, create an OAuth client of type **TVs and Limited Input devices** (adding your Google account as a test user if the consent screen is in testing), and set both `YAAI_YOUTUBE_CLIENT_ID` and `YAAI_YOUTUBE_CLIENT_SECRET` in `apps/native/.env`, then launch:

```sh
pnpm --filter @yaai/native dev
```

Every launch automatically loads `.env.local` before `.env` from the app, repository root, then `packages/ui-gpui`. Existing shell variables win. Paths are resolved from the build-time workspace location, including when launching the binary from another directory. Missing files are optional; invalid files stop startup. Files use dotenv syntax; shell commands are never executed.

The development and build commands bundle mpv, standalone yt-dlp with EJS, and Bun beside the executable. Ship the entire `playback/` directory with `yaai-native`; users need no separately installed playback tools. For a direct Cargo launch, first run `bin/playback-runtime debug`. libmpv streams paired video and audio inside the app window without downloading or transcoding the complete video.

Choose Sign in and enter the displayed code at Google's verification page. After consent, the window shows your YouTube TV Home feed with thumbnails and titles. Select a title to watch inside the same app window. Enter pauses/resumes, Left/Right seek, Up/Down adjust volume, and Escape returns to the same library row. Closing the library also stops its player. A failed video leaves the list available for retry. Subtitles and player text overlays are disabled in this POC.

Google OAuth authorizes account collections and playback history; its credentials are never passed to mpv or yt-dlp. Private, age-restricted or YouTube-blocked streams may fail, even when their titles appear in the list. Keep yt-dlp current if YouTube changes its stream protocol. This POC embeds libmpv SDR frames in GPUI. Playback initially prefers 720p and the quality picker can switch to higher resolutions. It uses CPU frame conversion and GPU uploads; hardware decoding, HDR fidelity and display/audio output need verification on your device. Builders need libmpv 0.42.0 (`brew install mpv` on macOS), plus the platform packaging tools described in `docs/tooling/playback-runtime.tool.md`.

SmartTube resolves Innertube player responses, deciphered stream URLs and DASH/HLS manifests before handing them to Android's ExoPlayer. This native POC uses yt-dlp for that evolving resolution work and mpv for native playback. Reference: [SmartTube](https://github.com/yuliskov/SmartTube), [MediaServiceCore](https://github.com/yuliskov/MediaServiceCore), [mpv manual](https://mpv.io/manual/stable/), [yt-dlp EJS](https://github.com/yt-dlp/yt-dlp/wiki/EJS).
