# yaai.os on Android TV

Build on Linux or macOS with Gradle 9.4.1, Android SDK 36, build tools 36, NDK 27.2.12479018 and the pinned Rust toolchain.
Set ANDROID_HOME to the SDK root and install both Rust targets with `rustup target add armv7-linux-androideabi aarch64-linux-android`.
From the repository root run `gradle -p apps/tv assembleDebug`. The APK under `apps/tv/build/outputs/apk/debug/`
includes native libraries for the 32-bit Shield and 64-bit ARM devices.

Install with `adb install -r apps/tv/build/outputs/apk/debug/*.apk`. Open `os.yaai.tv/.HomeActivity` before selecting it
as Home. Keep your current launcher installed and enabled. Record its component before installing with
`adb shell cmd package resolve-activity --brief -a android.intent.action.MAIN -c android.intent.category.HOME`.

To undo a Home change, run `adb shell cmd package set-home-activity PACKAGE/ACTIVITY` with that original component.

## Using the remote

- Press Home and choose a viewer. Select Home again to switch collections. Choose Videos between Library and Live to open YouTube. At the root Back focuses the Home action, then its tab.
- Open Library to switch profiles or choose a server. Hold OK on a library to pin it to Home. Hold OK on a playable title to add it to the queue.
- During playback, Menu shows controls and Down opens Play next. Back returns to the controls. More groups secondary actions. For music use Lyrics to switch views. Press Up for the timeline, Left or Right to preview, OK to seek or Back to cancel. Previews show a time alone if a frame is unavailable.
- Open Settings, choose Appearance and switch Liquid Glass off for opaque controls. Reduce motion is independent. Both settings belong to the selected viewer.
- In Settings, Default Home app opens the Android chooser. Device settings opens native settings. On supported projectors, Projector and inputs lists connected HDMI ports and firmware controls. Keep the manufacturer launcher enabled for projection tools. Auto focus can reset saved keystone adjustments.

## Update a provisioned development Shield

Run `gradle -p apps/tv assembleHousehold` on the original development machine. This private build keeps the
local debug certificate so an update preserves profiles, pairing and device settings. It disables debugging and
omits the one-use account pipe reader. Keep the local signing key private. Never distribute this build.

Verify the existing and replacement certificates match before installing. Use the SDK build tools’ `apksigner verify --print-certs`
on both APKs. Then run `adb install -r apps/tv/build/outputs/apk/household/yaai-tv-household.apk`.
If Android rejects the signature, keep the installed app and its data. Rebuild with the original signing key.
The unsigned `assembleRelease` output requires separate distribution signing.

## Check styled dialogue on the Shield

Build and install the matching debug APK first. This test restarts yaai.os and displays a short subtitle fixture.
Run it while playback is idle. It uses a separate test APK and no media account.

```sh
gradle -p apps/tv assembleDebugAndroidTest
adb install -r -t apps/tv/build/outputs/apk/androidTest/debug/yaai-tv-debug-androidTest.apk
adb shell am instrument -w os.yaai.tv.test/os.yaai.tv.DialogueCheck
```

To verify remote scrolling and focus restoration for long credits or titles, use
`adb shell am instrument -w -e check details os.yaai.tv.test/os.yaai.tv.DialogueCheck`
and check for `details=passed` with result code `-1`.

For the default run look for `dialogue=passed` and result code `-1`. Remove only the test APK with
`adb uninstall os.yaai.tv.test` and press Home to return to the launcher.

## Player artwork

The player icons use Nucleo UI at 18 units with a monochrome theme tint. Preserve cutouts when converting licensed layers. Keep the artwork with this private application. The source collection is available in the owner's Nucleo account.

## Preview Vision controls

Only a debug APK includes the gallery. On a development TV run
`adb shell am start -S -n os.yaai.tv/.VisionGallery --es case music --es locale fr-CA`.
Use `navigation`, `choices`, `music` or `playback`. Add `--ez opaque true` for solid navigation.
The gallery never opens a viewer session. Back exits a specimen.

## Private release updates

Use a fine-grained GitHub token restricted to this repository with read-only Contents access. With the device
connected over trusted ADB, supply it through standard input and restart Home. Replace the serial first.

```bash
tv=DEVICE_SERIAL
read -rs -p 'Read-only release token: ' token
printf '%s' "$token" | adb -s "$tv" shell content write --uri content://os.yaai.tv.token/release
unset token
adb -s "$tv" shell am start -S -n os.yaai.tv/.HomeActivity
```

To clear the credential, run the same write with empty input. Revoke an unused token in GitHub.
Home checks at startup and hourly. Select the download icon after Settings and follow Android’s install prompts.
On first use, allow installs from yaai.os in Android settings. If the Shield returns to the viewer picker,
select a viewer and choose Update again. Select Install when Android asks.
Use the same signing identity for all releases. Never share the private APK or the keystore.

## Provision the HY450 Max

Install the same signed universal release on the projector. Verify the selected ADB serial and Android 11 or
later first. Keep the projector’s existing launcher enabled. The development machine stores the shared Shield
and projector credential in `~/.config/yaai.os/tv-release.env` with mode 0600. Use it only during provisioning.

```bash
(
  set -eu
  tv=PROJECTOR_SERIAL
  source "$HOME/.config/yaai.os/tv-release.env"
  printf '%s' "${YAAI_TV_RELEASE_TOKEN:?}" | adb -s "$tv" shell content write --uri content://os.yaai.tv.token/release
  adb -s "$tv" shell am start -S -n os.yaai.tv/.HomeActivity
)
```

Repeat after rotation on each device. Revoking this credential stops private release checks on both devices.
