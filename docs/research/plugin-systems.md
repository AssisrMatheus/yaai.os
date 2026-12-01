---
description: Research notes on four plugin systems (libretro, Zed, Jellyfin, Silo); contract, isolation, trust, distribution and licence.
tags: [research, plugins]
---

# Plugin systems surveyed

Research only: nothing here is a decision. It records how four systems from the owner's brief let outside code extend
a host, read from each project's own repository on 2026-12-01. A line starting with **Inference** is a reading of the
evidence, not a statement by the source. The media clients that use some of these are in [[research/media-sources]]
and [[research/video-playback]].

## Comparison

| System   | A plugin is                                 | Runs                                  | Contract                                 | Licence                                           |
| -------- | ------------------------------------------- | ------------------------------------- | ---------------------------------------- | ------------------------------------------------- |
| libretro | A core: one library exporting a fixed C API | Inside the frontend, as native code   | One header, API version 1                | Header: permissive notice; RetroArch: GPL v3      |
| Zed      | A Git repository with a manifest            | In a WebAssembly runtime, in the host | Versioned WIT interfaces                 | API crate Apache-2.0; host crate GPL-3.0-or-later |
| Jellyfin | A set of .NET assemblies with a manifest    | Inside the server process             | The server's own types, gated by ABI     | GPL v2                                            |
| Silo     | A separate executable with a manifest       | As its own process, over gRPC         | Protobuf capability families, each `.v1` | SDK Apache-2.0; server and plugins AGPL-3.0       |

## libretro

A core exports about 25 functions (`retro_init`, `retro_load_game`, `retro_run`, `retro_serialize`, ...) and receives
six callbacks from the frontend: environment, video refresh, audio sample, audio sample batch, input poll and input
state.

- **Inverted control.** The frontend calls `retro_run` once per frame; the core pushes one video frame and its audio
  through the callbacks. The core owns no window, no audio device and no input device.
- **One negotiation channel.** Everything else goes through the environment callback: the header defines 103
  commands, some behind an experimental flag. Pixel format, hardware rendering, core options, a virtual file system
  and the interface language are all requested this way.
- **Abstract input.** A core sees a virtual pad with sixteen named buttons (four directions, four face buttons, Start,
  Select, three shoulder pairs), never the physical device.
- **State as bytes.** `retro_serialize` and `retro_unserialize` make a save state an opaque buffer the frontend
  stores.
- **Video formats.** Four pixel formats are defined, the newest a 10-bit one.
- **Not only games.** RetroArch's own tree carries media cores: FFmpeg, mpv, an image viewer and a video processor.

Moonfin embeds this contract: it has a native libretro host and falls back to an emulator in a web view for systems
the native host does not cover. Its cores are downloaded on demand on Android, Windows and Linux, bundled on macOS,
and fixed at six on iPhone and Apple TV "because the App Store forbids downloading executable code".

**Inference**: the libretro contract has no isolation; a core is native code with the frontend's rights. Its strength
is the shape: the host owns every device and the plugin only answers "run one frame". That shape matches a host that
owns the screen, the audio output and a remote with directions, OK and Back.

## Zed

An extension is a Git repository with an `extension.toml` (id, name, version, schema version, authors, description,
repository). Most need no code: languages, themes, icon themes and snippets are data files. Procedural parts are Rust
compiled to `wasm32-wasip2`, implementing one trait and registered with a macro.

- **Interfaces.** The newest interface set holds files for the extension itself, language servers, debug adapters,
  context servers, slash commands, an HTTP client, GitHub, Node.js, platform, process and common types. Earlier sets
  stay in the tree side by side, one folder per API version.
- **Capabilities.** Three are documented: `process:exec`, `download_file` and `npm:install`. The user grants them in
  settings and can narrow each (a command, a host, a package); a call without the capability returns an error.
- **Publishing.** Since 2025-10-01 an extension repository must carry one of a short list of accepted licences.
- **Themes.** A theme is a JSON file; it carries no code.

**Inference**: none of the interface files describes drawing, so an extension cannot add its own interface to the
editor; it supplies data and background services, and the host draws everything. Themes as plain data are the
closest surveyed precedent for a design system that stays private to a theme.

## Jellyfin

A plugin is a folder of assemblies with a manifest (id, name, owner, category, version, target ABI, changelog,
assemblies, auto-update). The server loads the assemblies into assembly load contexts and lets a plugin register
services into the server's dependency container.

- **Compatibility.** A manifest's target ABI is compared with the server version; a mismatch marks the plugin not
  supported. Other states are active, restart, disabled, malfunctioned, superseded and deleted.
- **Failure handling.** A plugin whose types or services fail to load is marked malfunctioned.
- **Integrity.** An installed package is checked against an MD5 checksum from its repository manifest.
- **Distribution.** An administrator adds a repository by the URL of its manifest, then installs from a catalogue.
  The third-party plugin read here asks for a server restart after install.
- **Reach.** That plugin (Moonbase, GPL-3.0) syncs settings, hosts a whole web app on the server, adds rating sources
  and serves game libraries, cores and firmware files to its clients.

**Inference**: a Jellyfin plugin runs with the server's full rights and against its internal types. MD5 detects a
damaged download, not a hostile one, so trust rests entirely on the administrator's choice of repository.

## Silo

A plugin is a separate binary. The host and SDK both depend on a subprocess plugin library and talk gRPC; a plugin
serves a runtime service plus one or more capability services, and answers a `manifest` subcommand so the host can
read its manifest without starting it.

- **Capabilities.** Sixteen families, each versioned: metadata provider, marker provider, media analyzer, image
  resolver, scheduled task, event consumer, auth provider, HTTP routes, request router, scan source, watch sync
  provider, network access provider, notification channel, issue tracker, audiobook backend, ebook backend.
- **Calling back.** A typed host service lets a plugin publish events, read host information, browse the catalogue,
  discover installed plugins, call another plugin over HTTP and write its own configuration.
- **Presentation.** The manifest carries typed copy for the admin interface (name, summary, description, setup
  steps, links, licence), with length limits. The plugin supplies words; the host draws them.
- **Catalogue.** A release enters the first-party catalogue only if its repository is bound to the plugin id, the tag
  is a published non-draft release newer than the listed one, and every asset URL is the expected one. A signed
  release carries a Sigstore bundle with a provenance attestation covering each binary; the catalogue records each
  binary's SHA-256.
- **Install.** From the catalogue, or by uploading "a trusted binary".
- **Scope limits.** The server's non-goals apply "in core, in a plugin, or in a client".

One third-party plugin has no Silo equivalent of its Plex build: "Plex has no plugin system", so there it runs as a
small service next to the server.

**Inference**: process separation contains a crash and makes the contract explicit and language-neutral, but it is
not a sandbox: the binary runs with the server's operating-system rights. Every capability is server-side; none lets
a plugin draw in a client.

## Across the four

- **Themes and interface.** No surveyed system lets a plugin draw arbitrary interface inside the host's own screens.
  Zed and Silo take data and draw it themselves; libretro hands the plugin a framebuffer and nothing else; Jellyfin
  plugins ship separate web views.
- **Versioning.** Each has an explicit version gate: an API version constant, per-version interface folders, a target
  ABI, a `.v1` suffix per capability.
- **Typed failure.** Jellyfin's states and Zed's capability errors make "the plugin could not" visible to the user.
- **Stores.** Downloading executable code is not allowed on some stores (Moonfin's note on its cores). Data-only
  extensions and code interpreted by a runtime the host ships are the forms that note leaves open (**inference**;
  no store policy was read).
- **Supply chain.** The checks range from none in the contract (libretro), through a repository licence rule (Zed)
  and MD5 (Jellyfin), to signed provenance (Silo).

**Inference**: for a message-driven host, the libretro and Silo shapes translate most directly: the host sends a
request or a tick, the plugin returns data, and the host alone updates state and draws.

## Unknowns

- No plugin was built or loaded; every statement is from source text and documentation.
- How Zed reviews and distributes published extensions was not read.
- Resource limits (memory, time) for a Zed extension or a Silo plugin were not found.
- How RetroArch distributes and verifies cores was not read; only the header and the bundled cores were.
- Whether Silo verifies a manually uploaded binary beyond its self-reported checksum was not established.
- Emby's plugin system, which Moonbase also targets, was not surveyed.

## References

- [libretro API header, RetroArch at 4184147, 2026-12-01](https://raw.githubusercontent.com/libretro/RetroArch/4184147/libretro-common/include/libretro.h)
- [RetroArch at 4184147, 2026-12-01](https://github.com/libretro/RetroArch/tree/4184147)
- [Zed: Developing Extensions](https://raw.githubusercontent.com/zed-industries/zed/e09d1f0/docs/src/extensions/developing-extensions.md)
- [Zed: Extension Capabilities](https://raw.githubusercontent.com/zed-industries/zed/e09d1f0/docs/src/extensions/capabilities.md)
- [Zed: Extension License Requirements](https://raw.githubusercontent.com/zed-industries/zed/e09d1f0/docs/src/extensions/publishing/license-requirements.md)
- [Zed at e09d1f0, 2026-12-01](https://github.com/zed-industries/zed/tree/e09d1f0)
- [Jellyfin server at 9514e36, 2026-12-01](https://github.com/jellyfin/jellyfin/tree/9514e36)
- [Silo plugin SDK at 2d33be0, 2026-11-29](https://github.com/Silo-Server/silo-plugin-sdk/tree/2d33be0)
- [Silo plugin catalogue at db3e809, 2026-11-28](https://github.com/Silo-Server/silo-plugins/tree/db3e809)
- [Silo server at 866af59, 2026-12-01](https://github.com/Silo-Server/silo-server/tree/866af59)
- [Silo non-goals](https://raw.githubusercontent.com/Silo-Server/silo-server/866af59/docs/non-goals.md)
- [Moonbase plugin at ed3c657, 2026-11-30](https://github.com/Moonfin-Client/Plugin/tree/ed3c657)
- [Moonfin wiki: Retro Games](https://raw.githubusercontent.com/wiki/Moonfin-Client/Moonfin-Core/Retro-Games.md)
