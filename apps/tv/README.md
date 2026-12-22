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

- Press Home and choose a viewer. Select Home again to jump to one of its shelves. Choose Videos between Library and Live to open YouTube. At the root Back focuses the Home action, then its tab.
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

Build locally with `bin/tv-release`. Run `bin/tv-release --publish` to consume the TV changeset, push the version and publish the signed APK. See [local release setup](../../tooling/tv-release/README.md).

From 0.1.3 choose **Settings → Check for updates**. Scan the QR with a phone on trusted home Wi-Fi and check the matching code. Open the GitHub link, choose only yaai.os and read-only Contents, generate the token and return to the phone page. Paste it there and send. The TV hosts the HTTP form for five minutes without enabling LAN remote. The QR fragment key encrypts the token against passive capture. HTTP cannot prevent an active attacker from replacing the page. Never share the QR. Older builds need one manual APK upgrade.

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

## Connect a service

Choose Settings → Connected services and select YouTube, Plex, Jellyfin or Twitch. Scan the QR code or
follow the manual instructions. Show step-by-step keeps the same code. Back returns to the code, then
cancels. For Jellyfin, enter your server address first and approve through Quick Connect.

### YouTube

Choose a viewer, then Settings → Connected services → YouTube → Connect. Scan the QR code with your phone, or
open `yt.be/activate` and enter the TV code. Back cancels. An existing connection opens Videos.
Disconnect only removes the selected viewer’s account.

Public release builds omit the household registration and follow SmartTube’s flow by default: they
retrieve YouTube TV's OAuth client credentials at runtime from YouTube's TV web app and cache them in
the local owner-only SQLite store. If YouTube TV's OAuth credentials cannot be retrieved, the TV falls
back to a local QR phone handoff (the same encrypted LAN flow used for private updates) that guides
the viewer to create a Google Cloud **TVs and Limited Input devices** OAuth client, paste its Client ID
and Client Secret on their phone, save them locally in SQLite, and continue straight into YouTube
sign-in. Use the household variant for a private registration or opt into it for debug with
`-PprivateTvTest=true`.
On a managed TV, the device administrator can override sign-in with a household-owned TV OAuth client
through Android application restrictions for `os.yaai.tv`. Set both string keys `youtubeClientId` and
`youtubeClientSecret`, then restart the app. An incomplete policy disables sign-in instead of falling
back. Never commit OAuth secrets to Git (`BP-SEC-001`).

The private APK talks directly to Google. Keep the signing machine’s tv-signing/youtube/tv-client.json
outside Git with only the clientId and clientSecret fields. Never redistribute the APK. Anyone holding
it can recover the TV registration. A new TV requires no household service or pairing file.

## Sleep timer

Choose Off or 1–10 hours in Settings. On Android TV players, enable **yaai.os Sleep timer** in Android
Accessibility when prompted, then choose the duration again. The service requests screen lock at
expiry so the player goes to sleep. It doesn't read the screen or monitor key presses.

On SHIELD, turn on **Turn off TV when SHIELD sleeps** under Device Preferences → Display & Sound →
Power control. Enable HDMI-CEC on the TV too. SHIELD sends Standby as it goes to sleep when it is
the active HDMI source. If you switch to another input, only SHIELD goes to sleep.

On HY450 Max build `Projector_20261201.110743`, yaai.os uses the projector’s own timed shutdown.
It keeps running when you switch apps. Choose Off to cancel, or select Cancel during the projector’s
15-second countdown at the end.

## Control the TV on your LAN

Turn on Settings → Local network remote and note the address and temporary key. Dismiss the dialog
with the TV remote. Use a trusted device on the same private IPv4 Wi-Fi or Ethernet subnet. Control
pauses outside yaai.os. Switching off revokes the key. A new launcher session starts with control off.

With Python 3.13 or newer built with TLS-PSK support, run this in an interactive Python console.
The pre-shared key authenticates both ends of this dedicated connection. No certificates are involved.

```python
import getpass, socket, ssl

address = input("TV IPv4 address without port: ")
key = bytes.fromhex(getpass.getpass("TV key: "))
context = ssl.SSLContext(ssl.PROTOCOL_TLS_CLIENT)
context.check_hostname = False
context.verify_mode = ssl.CERT_NONE
context.maximum_version = ssl.TLSVersion.TLSv1_2
context.set_ciphers("ECDHE-PSK-CHACHA20-POLY1305")
context.set_psk_client_callback(lambda hint: ("yaai", key))

def send(command):
    with socket.create_connection((address, 8765), timeout=3) as raw:
        with context.wrap_socket(raw) as client:
            client.sendall(command.encode("ascii") + b"\n")
            return client.makefile("rb").readline(4096).decode("utf-8").strip()

print(send("status"))
```

Send one line of up to 191 ASCII bytes per connection. An `accepted` reply means the command passed
validation. The TV must still have focus and Android can decline a request.

- Use `up`, `down`, `left`, `right`, `ok`, `back`, `menu` or `playpause` in the launcher.
- Send an Android settings action such as `android.settings.WIFI_SETTINGS` or `launch com.example.tv`.
- Send `install` to choose an APK already on the device or USB. Use the physical remote for the Android
  picker, any installation permission prompt and confirmation. Some firmware omits the picker.

This interface cannot run shell commands, send global keys, install silently or restore ADB.
Android 14 Settings is a privileged firmware component. Sideloading a normal APK cannot restore the OEM platform signature, shared system identity or privileged permissions. A failed intent alone cannot establish whether the package was removed.

Use `bin/tv-remote` for authenticated commands with the session key on stdin. Examples include
`status`, `shell am start -a android.settings.WIFI_SETTINGS`, `shell input keyevent 22` and
`launch com.android.settings`. The client maps the supported subset to protocol commands.
Status lists build and board information, known Settings and projector packages, accessible controls and shutdown permission at connection startup. Choose Device settings to open the full native drawer. If the firmware omits the standard Settings action, yaai.os tries the installed Android TV and Android Settings activities directly.
An unavailable package may be absent or hidden by the firmware. Acknowledgement does not prove an activity opened.
