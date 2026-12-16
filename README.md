# yaai.os

yaai.os brings YouTube, Twitch, live TV and your Plex or Jellyfin library to one Android TV home screen.

**[Download the Android TV APK](https://github.com/AssisrMatheus/yaai.os/releases/latest/download/yaai-tv.apk)**

[![TV release](https://img.shields.io/github/v/release/AssisrMatheus/yaai.os?sort=date&label=Android%20TV)](https://github.com/AssisrMatheus/yaai.os/releases/latest)
[![Build and tests](https://github.com/AssisrMatheus/yaai.os/actions/workflows/check.yml/badge.svg?branch=main)](https://github.com/AssisrMatheus/yaai.os/actions/workflows/check.yml)

[![Switch profiles, browse Home, Library, Videos and Live, open the TV guide and player, then see Settings and the Dusk screensaver](.github/media/yaai-tv.webp)](.github/media/yaai-tv.mp4?raw=true)

[Watch the 20-second tour](.github/media/yaai-tv.mp4?raw=true) on NVIDIA Shield. We combined Shield recordings with recreated shelves, an example TV guide and [public-domain stills](.github/media/sources.md).

## Pick up where you left off

Press Resume on Home to jump back into an episode without opening another app. In our NVIDIA Shield recording, the Resume button appeared about a second after the profile picker closed.

Pin a library, open your YouTube subscriptions in Videos or catch a Twitch stream in Live. In TV, you can browse the guide while your channel keeps playing.

Turn on SponsorBlock for YouTube in Settings. For 4K and HDR, you need a compatible stream, device and display.

yaai.os reads ahead to reduce buffering. In a [Shield test](.agents/state/handoff/2026-12-12-vision-shield.md#shield-evidence), the player stayed ready through 18 simulated read failures.

## Set up your TV

Install the APK and open yaai.os before you choose a default home screen. Keep your current launcher installed so you can switch back. See [remote controls and setup](apps/tv/README.md) for details.

## Run from source

Follow the [development setup](CONTRIBUTING.md#set-up) on macOS, Linux or WSL. To try the [desktop sample library](apps/native/README.md) on macOS or Linux, run the following from the repository root.

```sh
pnpm --filter @yaai/native build
target/release/yaai-native --theme vision
```
