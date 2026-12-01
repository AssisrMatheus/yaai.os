# Linux sample library

Build with `cargo build --release --locked -p yaai-linux` and run `target/release/yaai-linux` under X11 or Wayland. Arrow keys move, Enter activates and Escape returns to the theme menu. The menu provides the theme and mode settings. From a title, Right enters the language setting.

Use `--theme orbit` to open the category rail or `--gallery` for component cases. Use `--disable <bundle-id>` or `--enable <bundle-id>` to change availability in argument order. Disabling the preferred theme selects the first enabled theme by ID. The launcher reports an error if every theme is disabled. Set `YAAI_BENCH_TRACE=1` to report cumulative GPUI render counts.
