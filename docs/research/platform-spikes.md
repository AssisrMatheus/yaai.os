---
description: What happened when a transparent Linux GPUI window took input over video and the mobile GPUI example started on an Android TV emulator.
tags: [research, platforms, video]
---

# Native surface and remote-input spikes

Checked 2026-12-01. These probes exercise host integration. The renderer dependency gate and the proposed Linux pin are in [[research/gpui]].

## Linux video and controls

LibVLC 3.0.24 played a generated 90-second, 30 fps red MPEG-4 clip on its own 640 × 360 X11 drawable. LibVLC reported Playing, 1.9 seconds elapsed and one active video output. An unmodified GPUI 0.3.14 snapshot opened a second window at the same position using a transparent background and a focus handle. A pure update mapped input to the colour of a 96 × 96 test control. The surface received keyboard focus inside a separate 960 × 600 Xvfb display, with xcompmgr and software Vulkan (Mesa llvmpipe). This kept the host desktop's active window undisturbed.

| Compositor capture | Red picture pixels | Control pixels | Input observed by the overlay |
| ------------------ | -----------------: | -------------: | ----------------------------- |
| Video alone        |            230,400 |              0 | —                             |
| Controls visible   |            221,184 |    9,216 green | —                             |
| Controls activated |            221,184 |     9,216 blue | Right, Enter                  |
| After Back         |            221,184 |    9,216 green | Escape                        |

All four captures contained 345,600 grey pixels outside the two windows. The control changed colour while the exposed video pixels stayed at RGB (254, 0, 0). No frame data passed through the GPUI process.

**Inference.** This X11 configuration can composite an interactive overlay without a GPUI fork. Two top-level windows aligned for an experiment do not establish atomic resize, fullscreen, stacking under other windows or hotplug handling. A shipping adapter must own the relationship over the whole surface lifecycle. A native Wayland sub-surface remains unverified. A separately positioned Wayland top-level would leave placement to the compositor. The sample used SDR with audio disabled. HDR metadata, Dolby profiles, subtitle blending, passthrough, a real display and the receiver were outside this probe.

### Reproduce the X11 capture

Prepare and build the display fixture using [[research/rendering-performance#Reproduction]]. The capture needs an X11-enabled VLC 3 binary, Xvfb with xauth, xcompmgr, xdotool, ffmpeg, ImageMagick and a Vulkan driver that can present to Xvfb. Use Mesa's software Vulkan driver for the measured configuration. On distributions with multiple installed Vulkan drivers, select the lavapipe ICD using `VK_DRIVER_FILES`. The script creates and authenticates its own isolated display. It saves four PNGs and checks the picture and control RGB values before reporting success.

```sh
sh tooling/ui-bench/probes/display/video.sh "$scratch/display/target/release/overlay" "$scratch/video"
```

A second run used VLC's dummy interface to create the same native X11 video target instead of an embedding host calling libVLC. The reproduction script uses that command-line route.

## Android TV window and D-pad

Google Android Emulator 37.3.10 launched a headless KVM Android TV x86_64 API 36 image (revision 4), profile `tv_1080p`, at 1920 × 1080 with SwiftShader. Android advertised both `android.software.leanback_only` and arm64-v8a through its native translation bridge. The attached target reported boot complete. The stock Zed platform selector has no Android implementation. The community mobile backend at `5f6afdb570ac2d14f239c8b1e81e483392e9afdd` uses `gpui-pre =0.3.12`. Its Android key table maps the four arrows, centre to Enter and Back to Escape. The example CI APK includes only arm64 libraries and declares the regular launcher activity.

`adb install -r` succeeded for the unmodified APK from that exact main-branch build. The activity started, then its process exited during emulator Vulkan initialization. A second launch returned to the TV launcher. The first crash's system log places the failure inside the emulator's Vulkan driver through the arm64 translation proxy. This establishes failure on this configuration. A native-ABI build or physical arm64 device could behave differently. Neither a stable GPUI window nor six-key operation was verified.

Reproduction uses the Android SDK's `emulator`, `platform-tools` and `system-images;android-36;android-tv;x86_64`. The SDK manager's emulator binary supports `-no-window -no-audio -no-snapshot -gpu swiftshader_indirect`. Download the CI artifact by name with `gh run download 45858107934 -R itsbalamurali/gpui-mobile -n gpui-example-debug.apk`. The APK SHA-256 was `6a95eb19af5978f08666b0e17ae870c5db51f5d9f83fb44f247801c3d6d361db`. Start its explicit component after Android reports boot complete:

```sh
adb -s emulator-5584 install -r app-debug.apk
adb -s emulator-5584 shell am start -W -n dev.gpui.mobile.example/dev.gpui.mobile.GpuiActivity
adb -s emulator-5584 shell pidof dev.gpui.mobile.example
adb -s emulator-5584 logcat -b crash -d
```

When an activity remains alive, capture its resting view, inject key codes 19–23 and 4, and compare focus, activation and Back before declaring remote support. Successful delivery by adb alone cannot demonstrate the app acted on a key.

The community crate expressly offers Apache-2.0 alongside GPL and AGPL. The dependency gate still rejected nine transitive crates on x86_64 Android with its default features disabled and development dependencies excluded. The affected licences were BSD-2-Clause, BSD-3-Clause, ISC and Zlib. An emulator installation or SDK upgrade cannot resolve that gate.

## Android TV video and controls

The upstream mobile example stopped before the controls could draw. No composed Android frame or input reached the proposed control surface. Media3's recommended native picture target is a SurfaceView. Android documents that a TextureView may convert HDR to SDR. The next eligible experiment needs a selected renderer backend and an independently owned video SurfaceView under a translucent control surface, then focus, Back and surface recreation tests. Physical HDR and audio tests need the actual TV and receiver.

**Recommendation.** Keep Android TV at the spike. The owner requested the native TV TEA proposal in [[adr/0020-native-android-tv.adr]]. It reuses the shared Rust model and behaviours. If reconsidering mobile GPUI, test a matching-ABI device before funding a platform crate. A custom GPUI backend, potentially using SDL for window, GPU and input services, adds ongoing platform and accessibility maintenance. Changing the renderer or permitting exceptions requires an owner decision.

## Covers

- `tooling/ui-bench/probes/display/overlay.rs`
- `tooling/ui-bench/probes/display/video.sh`

## References

- [Upstream platform dispatch](https://github.com/zed-industries/zed/blob/e09d1f018fca98faff8e8eb3c8beddf9d29e2231/crates/gpui_platform/src/gpui_platform.rs)
- [Community backend licence and pinned dependencies](https://github.com/itsbalamurali/gpui-mobile/blob/5f6afdb570ac2d14f239c8b1e81e483392e9afdd/Cargo.toml)
- [Community backend licence choices and supported targets](https://github.com/itsbalamurali/gpui-mobile/blob/5f6afdb570ac2d14f239c8b1e81e483392e9afdd/README.md)
- [Android key mapping](https://github.com/itsbalamurali/gpui-mobile/blob/5f6afdb570ac2d14f239c8b1e81e483392e9afdd/src/android/keyboard.rs)
- [Upstream Android build tested](https://github.com/itsbalamurali/gpui-mobile/actions/runs/45858107934)
- [Google Android TV emulator images](https://dl.google.com/android/repository/sys-img/android-tv/sys-img2-3.xml)
- [Android HDR surfaces and display capabilities](https://developer.android.com/media/grow/hdr-playback)
- [Media3 format support](https://developer.android.com/media/media3/exoplayer/supported-formats)
- [LibVLC native player and licensing](https://www.videolan.org/vlc/libvlc.html)
