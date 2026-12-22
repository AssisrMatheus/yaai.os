---
description: Run the Android TV emulator, install the current app, drive the remote and verify a change before using the Shield.
tags: [repo, android, testing]
---

# Android TV testing

Use the emulator first for small UI fixes, focus, D-pad navigation, Back, loading states and layout. Keep it running across edits and repeat the failing path there. Use the Shield for final hardware checks, real accounts, HDMI output, audio, codecs and device performance. A minor change can stop at the emulator when it answers the question and the user has not requested hardware verification. Record which device you actually tested.

## Start or reuse the emulator

For first-run checks, use a separate disposable AVD or a fresh Android user. Never use `-wipe-data` on the shared AVD. The emulator can replace its saved disk before starting a read-only session.

Run from the repository root on the Linux development host. Use Bash. The existing `yaai_spike_tv` Android TV 36 AVD uses x86_64. Set up each shell that runs commands.

```bash
export ANDROID_HOME="$HOME/.cache/yaai-render-spikes/sdk"
gradle_bins=("$HOME"/.gradle/wrapper/dists/gradle-9.4.1-bin/*/gradle-9.4.1/bin)
export PATH="$ANDROID_HOME/platform-tools:$ANDROID_HOME/emulator:${gradle_bins[0]}:$PATH"
emulator -list-avds
adb devices -l
```

For an existing emulator, check its name with `adb -s emulator-5554 emu avd name`. If the AVD is stopped, run this in a separate long-lived terminal. Omit `-no-window` for a visible window.

```bash
emulator -avd yaai_spike_tv -no-window -no-audio -no-snapshot -gpu swiftshader_indirect
```

Run `adb devices -l` again. Set `tv` to the emulator serial shown there. Always target it explicitly, especially when a network Shield is connected. Repeat the last command until it prints `1` before installing. If the device stays offline, inspect the emulator terminal.

```bash
tv=emulator-5554
adb -s "$tv" wait-for-device
adb -s "$tv" emu avd name
adb -s "$tv" shell getprop sys.boot_completed
```

## Install the current checkout

Skip this section to explore an already installed build. For changed code, rebuild. The standard TV APK packages ARMv7 and ARM64. Build the matching x86_64 Rust library, replace the native libraries in a temporary copy of the debug APK, then align and sign it. This leaves the Gradle outputs intact. The host needs the Android SDK, Gradle and ARM targets in `apps/tv/README.md`, plus `rustup target add x86_64-linux-android` once. Cargo reuses unchanged inputs.

```bash
(
  set -eu
  gradle -p apps/tv assembleDebug
  export ANDROID_NDK_HOME="$ANDROID_HOME/ndk/27.2.12479018"
  export PATH="$ANDROID_NDK_HOME/toolchains/llvm/prebuilt/linux-x86_64/bin:$PATH"
  export CC_x86_64_linux_android=x86_64-linux-android30-clang
  export CARGO_TARGET_X86_64_LINUX_ANDROID_LINKER="$CC_x86_64_linux_android"
  export AR_x86_64_linux_android=llvm-ar
  cargo build --locked --target x86_64-linux-android -p yaai-tv
  tmp=$(mktemp -d)
  mkdir -p "$tmp/lib/x86_64"
  llvm-strip -o "$tmp/lib/x86_64/libyaai_tv.so" target/x86_64-linux-android/debug/libyaai_tv.so
  cp apps/tv/build/outputs/apk/debug/yaai-tv-debug.apk "$tmp/input.apk"
  cd "$tmp"
  zip -qd input.apk 'lib/*'
  zip -q0 input.apk lib/x86_64/libyaai_tv.so
  tools="$ANDROID_HOME/build-tools/36.0.0"
  "$tools/zipalign" -P 16 -f 4 input.apk aligned.apk
  "$tools/apksigner" sign --ks "$HOME/.android/debug.keystore" --ks-pass pass:android --out emulator.apk aligned.apk
  adb -s "$tv" install -r -t emulator.apk
)
```

Check for `Success`. On a signature mismatch, check the serial and signing key before proceeding. Preserve existing app data and launcher settings. Start the activity explicitly.

```bash
adb -s "$tv" shell am start -n os.yaai.tv/.HomeActivity
```

## Drive the remote and check the result

For a visual change, compare captures from the same starting state. Check the first usable frame, settled content and return from an action. Use the remote alone to find clipped labels, moving targets and lost focus. Check disconnected and failed loads separately. See [AI for UI prompts](https://aiforui.dev/prompts) and [[repo/writing#Interface copy]].

After launch, use the screenshot command below to locate focus if the starting state is unknown. For a predictable path, send several key codes in one command and inspect one fresh screenshot at the destination. For example, with Home focused in the top bar, `adb -s "$tv" shell input keyevent 22 22 22 21` moves Right three times and Left once to Videos. For a path that calls for Down, Right, Down, Down, use the following command.

```bash
adb -s "$tv" shell input keyevent 20 22 20 20
```

| Up  | Down | Left | Right | OK  | Back | Play/pause |
| --- | ---- | ---- | ----- | --- | ---- | ---------- |
| 19  | 20   | 21   | 22    | 23  | 4    | 85         |

Pause at an unknown focus position, a loading boundary, an unexpected dialog or a step whose result determines the next input. Check individual steps when the intermediate state itself is under test. If the sequence misses, locate focus again and retry in shorter groups. The same batching rule applies to the Shield.

Capture after the UI settles. Open the printed PNG and inspect the relevant crop. Use the full frame to locate focus or compare overall layout. Retry a blank or loading frame.

```bash
frame=$(mktemp --suffix=.png)
adb -s "$tv" exec-out screencap -p > "$frame"
printf '%s\n' "$frame"
```

For a crash, check `adb -s "$tv" logcat -b crash -d`. Record the starting state, inputs, expected and observed result, build and capture path. Stop an emulator you started when finished with `adb -s "$tv" emu kill`. Leave a borrowed emulator running.

## Check the Shield

Use the Shield serial from `adb devices -l` with `adb -s` for remote input. Use the normal household build for deployment. Capture the actual HDMI output with [[tooling/elgato.tool#Commands]] after each known sequence. Record a clip when the transition itself matters.

### Sleep timer on an Android TV player

This check can put the TV and player to sleep. Use an idle player with permission to turn off its display. Install the matching Android test APK. With no active timer, run `adb -s "$tv" shell am instrument -w -e check prepareSleep os.yaai.tv.test/os.yaai.tv.DialogueCheck`. The fixture represents a timer with 20 seconds remaining.

Instrumentation restarts the app process. With the viewer’s consent, enable or reconnect only yaai.os Sleep timer under Accessibility after the fixture finishes. Leave other services unchanged. Start `os.yaai.tv/.HomeActivity` before the deadline. Verify the service is bound with `dumpsys accessibility`. Home handles expiry. Check `dumpsys power` for sleep and `dumpsys hdmi_control` for a new outgoing Standby (opcode 36). On the Shield, expect Standby only when it was the active HDMI source. Remove the test APK when finished.
