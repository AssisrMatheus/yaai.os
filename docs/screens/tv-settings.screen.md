---
description: Adjust the active viewer’s preferences in a dedicated Settings destination.
tags: [screens, tv]
---

# TV settings

## Name

Settings, a full-screen destination from [[screens/tv-home.screen]].

## Description

Review and change this viewer’s preferences. Keep device settings reachable without an account.

## View

```text
Current section       Preference                 Current value
                      Next preference            Current value
                      Subsection
```

## Data

Use the active viewer’s saved preferences. Keep device language and preferred subtitle language separate.

## States

At the root show the viewer and available sections. Inside a group expose current values.
Inside a choice list mark the saved value separately from focus. Show slow saves in the current page. Back can leave while storage finishes. On failure offer retry or cancellation in the same column.

## Lifecycle

Retain the calling collection while inside Settings. Close the stack on a new Home request.
Discard late completions for a closed page or a previous viewer.

## Props

Viewer, saved preferences, available destinations and return focus.

## Events

Open a group, choose a value, toggle a switch, show or hide a Home section, switch viewer or open device settings.

## Hooks and callbacks

Save one replacement for the active viewer. Apply a successful change immediately and keep the
edited row focused. Cancelling a choice leaves the saved value intact.

## Behaviours

Always offer Check for updates, even without viewer preferences. Bypass the hourly timer. Show the installed version and distinguish checking, current, available, connection failure and missing or denied access. Offer retry, explicit installation and access replacement. Use the same verified installer as Home. Missing or denied access opens [[screens/service-pairing.screen]] for GitHub. The temporary setup listener is separate from the remote. Bind only to the active private Wi-Fi or Ethernet address and accept only direct private subnet peers. Back cancels without replacing a credential or starting an install.

Settings → Shelf order lists Home, Library, Videos and Live. Select a shelf and move it up or down, or reset the scope. Available service and TV rows appear after browsing them. Orders belong to the viewer. Unlisted shelves follow in the default order of [[screens/tv-home.screen#For you]].

Open Appearance for scale, density, material, motion and primary color. Preview each color while browsing. Confirm to save for this viewer alone or go Back to discard the preview. Open Playback for speed. Open Subtitles for everything about subtitles.
YouTube has separate community choices. Home categories chooses which of Continue watching, Recently added, YouTube and Watch later appear on Home and manages pinned libraries. Shelf order alone sets where they appear. Watch later reads Hidden and offers no choice while YouTube is hidden. The only visible feed offers none either.
Offer Switch profile and Connected services. Choose a service to connect, manage library shortcuts or confirm disconnection for this viewer only.
Under Connected services → YouTube, offer Change channel for connected viewers. Open [[screens/youtube-channel-picker.screen]] without disconnecting.

Connected services lists Plex, Jellyfin, YouTube, Twitch and Live TV. Show the active viewer’s saved connection status without contacting providers. Offer Connect through the same [[screens/service-pairing.screen]] flows, or Open and confirmed Disconnect for saved accounts. Retain library shortcut management. Return focus to the service on cancellation or disconnect. Background updates cannot move focus outside Settings. See [[screens/youtube-library.screen]].

For Live TV offer Add source when empty. With a saved source, show M3U or Xtream, Open guide, Edit source, Replace source and Delete source. Reuse the private [[screens/live-tv.screen]] form. Confirm deletion with the effect on channels and saved choices. Default to Cancel. Refresh after changes.
Reach common switches in one activation within their group. Show a choice list for other values.

### Edit profile

Open Edit profile to see the active viewer’s avatar and name. Rename shows the current name as a placeholder in an empty field so typing replaces it even on keyboards that collapse selections. Cancelling leaves the current name unchanged. Trim and validate as in [[specs/profile-store.spec#Device storage]]. Save by profile ID without switching sessions. Offer Avatar and the same Primary color choices as Appearance. Preview the emoji on each color. Saving updates Home, Settings and the profile picker.

Clear search history sits last. It forgets the active viewer’s remembered searches after one confirmation and leaves other profiles untouched. Report the result in place and stay on the row.

Avatar opens a six-column grid of 24 emoji on the viewer’s primary color. Start on the saved choice and distinguish its check from the focus ring. Directions move in the grid, OK or a pointer saves and Back cancels. Return to the edited row. Use the first emoji for existing profiles without a choice.

### Subtitles

Subtitles lists, in order: Show subtitles, Language, Size, Style, Text color and Position. The panel during playback
uses the same names.
Beside the list show a sample frame: a dark picture with one subtitle line drawn exactly as playback draws it. In the
list it shows the saved look. In a choice list it follows focus, so each style, color, size or position is seen before
it is chosen. Confirm saves for this viewer; Back keeps the saved look.

- Style: Clear is the default, white text with a soft shadow and no box. Outline draws a solid dark edge for bright
  pictures. Shaded draws a translucent dark box behind each line.
- Text color: White by default, or Yellow.
- Size: 80, 100 or 120 percent of the base size.
- Position: Low by default, or Raised for pictures with text or detail near the bottom edge.
- Timing is not a preference. It belongs to one playback and lives in [[screens/tv-subtitle-controls.screen]].

### Device controls

Open Screensaver to choose Off (default), 1, 2, 5, 10 or 15 minutes of inactivity, toggle dimming before it starts, or preview now. Save on this TV across profiles. Preview works even when disabled. The idle delay does not affect the automatic NASA and Dusk background in [[screens/tv-home.screen#Featured artwork]]. Back returns to the same row.

Sleep timer is device-wide. Offer Off and every whole hour from 1 through 10. Show remaining time. Replace or cancel the prior alarm when selected. Act once at expiry. Never open Settings at expiry or replay an expired alarm after reboot.

On the Shield and other Android TV players, use normal device sleep. Android handles TV standby over HDMI-CEC as part of sleep when power control is enabled. The Shield sends Standby only when it is the active HDMI source. Never toggle TV power.

If the viewer has yet to enable the yaai.os Sleep timer accessibility service, explain its lock-screen action and offer Accessibility settings or Cancel before scheduling. Keep the checkmark on the saved choice. Ask the viewer to select a duration again after setup. Off always works without setup. The service must not read the screen, observe input or subscribe to accessibility events. Report failure if Android refuses sleep.

On HY450 Max firmware `Projector_20261201.110743`, hand the selected duration to the system’s MagcubicOS timed shutdown service while Settings is open. It owns the countdown and gives the viewer 15 seconds to cancel at expiry. Off cancels the same timer. Keep the previous choice if the service refuses a change. Never arm a second alarm or restart the countdown when returning Home.

Remote commands are independent of the system Settings app. Do not offer a Developer options shortcut. An explicit remote intent may ask Android to open a panel. Report package visibility, enabled state, Android version and resolvable Settings handlers through authenticated read-only status without opening anything.

Local network remote is device-wide and off at startup. OK toggles it and shows the address and a fresh private key on enable. Keep the key only for this launcher session. Pause control outside the foreground, discard pending input on exit or disable and revoke the key on disable. Only accept authenticated commands on the directly connected private Wi-Fi or Ethernet subnet. Reject VPN and public connections.

Accept TV keys in this window, explicit Android settings actions, installed application launches and requests to choose an APK in the system picker. Leave file choice, install permission and confirmation to Android and the person holding the remote. Never run shell text or inject global input. See the TV README for the protocol.

### Projector and inputs

Keep one Device settings entry for the native Android drawer. Leave individual network, Bluetooth and application panels inside Android.

Some HY450 Max builds omit the standard Settings action but keep Android TV Settings. If the general Settings action fails, try the exported system activity `com.android.tv.settings/.MainSettings`, then `com.android.settings/.Settings` when available. Apply this fallback only to general Settings. Keep specific panel requests separate.
When Android reports no handler for general Settings, try the native drawer directly without an action. If neither native activity opens, still try the general action in case package visibility hid its handler.

Authenticated remote status includes the build display ID, board, hardware, reported chip model when available, known projection and input package states, accessible firmware activities and accessible native Settings destinations. Omit serial numbers, account data and unrelated installed apps. Discovery must leave the picture and input unchanged.

Device settings opens Android settings. Default Home app requests the Android Home role for a result so the system knows which package is applying. Fall back to the system Home settings screen. Neither requires a viewer. Keep the stock launcher enabled because it can own projection, calibration and remote controls.

Show Projector settings only when a known system projector menu or correction activity is accessible. HDMI ports, model names and input apps alone never qualify. On MagcubicOS, open its projection menu through the exported settings screen. The first tile leads to installation, zoom, focus, four-corner correction, screen recognition, obstacle avoidance, manual correction and reset as supported. Leave switch values and calibration to the firmware. Never substitute touch sensor calibration for manual keystone.

On HY450 Max firmware `Projector_20261201.110743`, offer One-touch calibration beside Projection settings when the MagcubicOS menu and camera are present. One press requests the same focus and image adjustment as the stock One-Touch Calibration row. Never open Intelligent Calibration. Ignore repeat presses while a request is pending, leave an active calibration alone and report a refused request. Discovery must never start calibration.

Offer Input source separately when input tools or connected ports exist. Recheck connected HDMI passthrough inputs when opening the list and before switching. Route them to the native TV handler or, when no handler is exposed, a fullscreen Android TvView passthrough session. Never capture or decode HDMI frames in the launcher. Release the session on leaving the screen. If Android blocks a destination, report the failure and retain Settings. Firmware can restrict individual tools to privileged apps.

The [HY450 Control project](https://github.com/visorcraft/HY450-Control) documents a retail H713 build, its native source and focus activities, and the calibration reset. [HDMI Launcher](https://github.com/vipluk/HDMI-Launcher) documents another Allwinner input path. [Clean Your TV](https://github.com/Gathin23/cleanyourtv/tree/main/examples/hotack-l018) documents the LuminaOS settings activity. Treat [M800](https://www.magcubic.com/products/magcubic-projector-m800) and [HY450 Max](https://www.magcubic.com/products/home-projector-hy450max) as separate device candidates. Detect capabilities at runtime. Verify the actual firmware, Home after reboot, remote return, HDMI signal changes, input delay and correction retention on hardware before claiming compatibility.

## Navigation

Preview opens [[screens/tv-screensaver.screen]].

Open [[screens/service-pairing.screen]] when a service issues a TV code.

Enter from Settings in [[screens/tv-home.screen]]. Back returns from a choice to its preference,
then to the originating group, then to the calling screen. Device settings opens the system destination.

## Input and accessibility

Up and Down move within the current list. OK activates the focused row. Back or Left returns one level.
Pointer input invokes the same action. Announce section changes, names, values and checked state.
Keep underlying content out of focus and accessibility traversal.

## Covers

- `apps/tv/src/main/kotlin/os/yaai/tv/LiveTv.kt`
- `apps/tv/src/library/bridge.rs`
- `apps/tv/src/androidTest/kotlin/os/yaai/tv/BrowseCheck.kt`
- `apps/tv/src/androidTest/kotlin/os/yaai/tv/DialogueCheck.kt`

- `apps/tv/src/main/kotlin/os/yaai/tv/TvUpdate.kt`
- `apps/tv/src/test/kotlin/os/yaai/tv/TvUpdateTest.kt`
- `apps/tv/src/main/kotlin/os/yaai/tv/SleepTimer.kt`
- `apps/tv/src/main/res/xml/sleep_timer.xml`
- `apps/tv/src/main/AndroidManifest.xml`
- `apps/tv/src/test/kotlin/os/yaai/tv/SleepTimerTest.kt`
- `apps/tv/src/remote.rs`
- `apps/tv/src/main/kotlin/os/yaai/tv/LanRemote.kt`

- `apps/tv/src/main/kotlin/os/yaai/tv/HomeActivity.kt`
- `apps/tv/src/main/kotlin/os/yaai/tv/ProfileAvatar.kt`
- `apps/tv/src/main/kotlin/os/yaai/tv/Projector.kt`
- `apps/tv/src/main/kotlin/os/yaai/tv/SettingsPage.kt`
- `apps/tv/src/main/kotlin/os/yaai/tv/SubtitleLook.kt`
- `apps/tv/src/main/kotlin/os/yaai/tv/SubtitleSample.kt`
- `apps/tv/src/main/kotlin/os/yaai/tv/ViewerSettings.kt`
- `apps/tv/src/main/res/layout/settings_page.xml`
- `apps/tv/src/main/res/layout/setting.xml`
- `apps/tv/src/main/res/drawable/orbit_icon.xml`
