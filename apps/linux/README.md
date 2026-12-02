# Linux sample library

Build with `cargo build --release --locked -p yaai-linux` and run `target/release/yaai-linux` under X11 or Wayland. Arrow keys move, Enter activates and Escape returns to the theme menu. The menu provides the theme and mode settings. From a title, Right enters the language setting.

Use `--theme orbit` to open the category rail or `--gallery` for component cases. Use `--disable <bundle-id>` or `--enable <bundle-id>` to change availability in argument order. Disabling the preferred theme selects the first enabled theme by ID. The launcher reports an error if every theme is disabled. Set `YAAI_BENCH_TRACE=1` to report cumulative GPUI render counts.

## YouTube proof of concept

Enable YouTube Data API v3 in your Google Cloud project and create an OAuth client of type **TVs and Limited Input devices**. If your consent screen is in testing, add the Google account you plan to use as a test user. Set `YAAI_YOUTUBE_CLIENT_ID` and `YAAI_YOUTUBE_CLIENT_SECRET` in your local environment, then launch:

```sh
cargo run -p yaai-linux -- --youtube
```

Choose Sign in and enter the displayed code at Google's verification page. After consent, the window shows your liked videos. Selecting a title opens its watch page in your system's YouTube URL handler, usually the default browser on Linux. The POC keeps its authorization in memory. Your browser or YouTube app manages its own playback session.
