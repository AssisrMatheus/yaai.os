---
description: Capture a still, a clip with sound or audio alone from the connected Elgato 4K X on Linux.
tags: [tooling, capture]
---

# Elgato capture

## Synopsis

```sh
bin/elgato /tmp/frame.png
bin/elgato /tmp/clip.mp4 --seconds 10
bin/elgato /tmp/sound.wav --seconds 5 --json
```

## Commands

The card shows the physical Shield's HDMI output. From known focus, batch predictable remote inputs and inspect
one fresh PNG at the destination. Pause sooner if the next action depends on the result or you need to check an
intermediate state. Retry blank or loading frames. Use a short clip to inspect transitions. See
[[repo/android-tv-testing#Drive the remote and check the result]] for an ADB example.

Give a new file path. PNG skips the first half second while the card settles, then takes one 1280×720 SDR frame. MP4 records 720p60 SDR H.264 with AAC stereo. WAV records 48 kHz stereo PCM.
Use Linux with FFmpeg (V4L2, PulseAudio, libx264) and pactl for sound. PipeWire's PulseAudio service works.
Connect one Elgato 4K X. Video uses its index 0 link under `/dev/v4l/by-id`. Sound uses its matching USB input from
`pactl list short sources`. Missing or ambiguous inputs fail without using a default camera or microphone.
A successful recording can still contain the card's no-signal screen or silence. Check the HDMI source before drawing conclusions.

## Options

Use 720p SDR for screenshots and routine tests. For MP4, `--nvenc` selects NVIDIA H.264 instead of software encoding.
Only for a test that requires a known HDR10 source, use `bin/elgato /tmp/hdr.mp4 --hdr10 --seconds 10`.
This requires v4l2-ctl and HEVC NVENC. It pipes 3840×2160 30 fps P010 frames to FFmpeg and labels the 10-bit video
BT.2020/PQ. It cannot detect the source transfer function, preserve mastering metadata or capture Dolby Vision metadata.
Use the source’s HDR10 output for compatibility tests. Never infer Dolby Vision support from this file.

`--seconds N` sets a positive whole duration for MP4 or WAV (default 5 seconds). `--json` prints the result as JSON.

## Exit codes

0 for help or success, 2 for invalid arguments or an existing destination, 1 for device, dependency or I/O failure.

## Output

Print the saved path in one summary line or a JSON object with a string field `path`. Publish the finished file without replacing an existing path.

Across 20 warm wrapper runs, help took 93 ms median and 102 ms p95.

## Covers

- `tooling/elgato/`
- `bin/elgato`
