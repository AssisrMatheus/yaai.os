# Elgato capture

Connect the 4K X on Linux and install FFmpeg and pactl. From the repository root, choose a new output path.

```sh
bin/elgato /tmp/frame.png
bin/elgato /tmp/clip.mp4 --seconds 10
bin/elgato /tmp/sound.wav
```

See the [capture guide](../../docs/tooling/elgato.tool.md) for inputs and formats.
