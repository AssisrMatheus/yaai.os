# Linux sample library

Build with `cargo build --release --locked -p yaai-linux` and run `target/release/yaai-linux` under X11 or Wayland. Arrow keys move, Enter activates and Escape returns to the theme menu. The menu provides the theme and mode settings. From a title, Right enters the language setting.

Use `--theme orbit` to open the category rail or `--gallery` for component cases. Use `--disable <bundle-id>` or `--enable <bundle-id>` to change availability in argument order. Disabling the preferred theme selects the first enabled theme by ID. The launcher reports an error if every theme is disabled. Set `YAAI_BENCH_TRACE=1` to report cumulative GPUI render counts.

## YouTube proof of concept

Enable YouTube Data API v3 in your Google Cloud project and create an OAuth client of type **TVs and Limited Input devices**. If your consent screen is in testing, add the Google account you plan to use as a test user. Set `YAAI_YOUTUBE_CLIENT_ID` and `YAAI_YOUTUBE_CLIENT_SECRET` in `apps/linux/.env`, then launch:

```sh
cargo run -p yaai-linux -- --youtube
```

Every launch automatically loads `.env.local` before `.env` from the app, repository root, then `packages/ui-gpui`. Existing shell variables win. Paths are resolved from the build-time workspace location, including when launching the binary from another directory. Missing files are optional; invalid files stop startup. Files use dotenv syntax; shell commands are never executed.

Install **mpv 0.42 or newer**, a current **yt-dlp with EJS** (`uv tool install 'yt-dlp[default]'`) and **Node.js 20 or newer**, all on PATH. mpv's yt-dlp hook resolves the selected video's streams and headers; mpv streams paired video and audio directly in its native window with hardware decoding requested and software fallback. Nothing downloads a complete video or transcodes it first.

Choose Sign in and enter the displayed code at Google's verification page. After consent, the window shows your liked videos with thumbnails and titles. Select a title to watch in a separate native player window. Enter pauses/resumes, Left/Right seek, Up/Down adjust volume, and Escape returns to the same library row. Closing the library also stops its player. A failed video leaves the list available for retry. Subtitles and player text overlays are disabled in this POC.

The POC keeps authorization in memory. Google OAuth authorizes the liked-video list; its credentials are never passed to mpv or yt-dlp. Private, age-restricted or YouTube-blocked streams may fail, even when their titles appear in the list. Keep yt-dlp current if YouTube changes its stream protocol. This native-window POC does not yet embed a video surface in GPUI, and hardware acceleration and display/audio output need verification on your device.

SmartTube resolves Innertube player responses, deciphered stream URLs and DASH/HLS manifests before handing them to Android's ExoPlayer. This Linux POC uses yt-dlp for that evolving resolution work and mpv for native playback. Reference: [SmartTube](https://github.com/yuliskov/SmartTube), [MediaServiceCore](https://github.com/yuliskov/MediaServiceCore), [mpv manual](https://mpv.io/manual/stable/), [yt-dlp EJS](https://github.com/yt-dlp/yt-dlp/wiki/EJS).
