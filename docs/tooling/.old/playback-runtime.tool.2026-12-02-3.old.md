---
description: Prepare the app-owned native playback dependencies for development and distribution.
superseded_by: '[[tooling/playback-runtime.tool]]'
commit: pending
tags: [old, tooling, playback]
---

# Playback runtime

## Synopsis

`bin/playback-runtime <debug|release> [--json]` prepares `target/<profile>/playback/` beside the app.
Example: `bin/playback-runtime debug`.

## Commands

Prepare downloads checksum-pinned mpv 0.42.0 and standalone yt-dlp 2026.11.23 (including EJS).
Copy the builder's Bun, requiring the exact root `.bun-version`. macOS arm64/x86_64 and Linux
arm64/x86_64 are supported. Linux uses mpv's self-contained AppImage with extraction enabled,
without requiring FUSE. macOS retains the complete mpv application and its frameworks.
Only the build machine needs curl, shasum, unzip/tar and Bun. The app never downloads executables.
The Linux app build bypasses Turbo caching because preparing the host-specific runtime writes outside `dist/`.
Distribute the executable and the entire sibling `playback/` directory together.
The operating system's graphics/audio drivers and standard system libraries remain platform prerequisites.

## Options

`--help` prints usage without side effects. `--json` prints a single object with `profile` and `ready`.

## Exit codes

0: runtime prepared and executables launch. 2: invalid arguments or unsupported target.
1: download, checksum, extraction or executable validation failed; repair the builder dependency and retry.

## Output

One verdict line on success. Build progress and actionable failures go to stderr.
Rebuild staging on every invocation; verified downloads are reused by checksum.

## Covers

- `tooling/playback-runtime/`
- `bin/playback-runtime`
- `.bun-version`
