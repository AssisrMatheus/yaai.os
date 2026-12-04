# Playback runtime

Run `bin/playback-runtime debug` or `bin/playback-runtime release` to prepare the
app's playback dependencies. Build machines need libmpv 0.42.0, curl, unzip, shasum and
the Bun version in the root `.bun-version`. Install mpv with Homebrew on macOS;
Linux builders need the libmpv development package, pkg-config and patchelf.

Ship `target/release/yaai-native` together with `target/release/playback/`.
The end user needs no separately installed mpv, yt-dlp, Python, Bun or Node.

See [the tool contract](../../docs/tooling/playback-runtime.tool.md).
