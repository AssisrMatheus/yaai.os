---
description: Prepare the app-owned native playback dependencies for development and distribution.
tags: [tooling, playback]
---

# Playback runtime

## Synopsis

`bin/playback-runtime <debug|release> [--json]` prepares `target/<profile>/playback/` beside the app.
Example: `bin/playback-runtime debug`.

## Commands

Prepare bundles builder-provided libmpv 0.42.0 and downloads checksum-pinned standalone yt-dlp 2026.11.23 (including EJS).
Unpack the standalone distribution during staging so each video can start the extractor directly. Copy the builder's Bun, requiring the exact root `.bun-version`. macOS arm64/x86_64 and Linux
arm64/x86_64 are supported.
The builder must also provide libmpv 0.42.0 (Homebrew mpv on macOS, the distribution development package on Linux). Copy its library dependency closure into `playback/lib/`, rewriting macOS loader references and signing the copies. The app loads only this bundled library. Stage the native `extract` launcher beside yt-dlp; it removes library OAuth configuration before replacing itself with the extractor. Linux builders also need pkg-config and patchelf; macOS builders need Homebrew and Xcode command line tools.
Only the build machine needs curl, unzip, shasum and Bun. The app never downloads executables.
The native app build bypasses Turbo caching because preparing the host-specific runtime writes outside `dist/`.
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
