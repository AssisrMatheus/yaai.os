---
description: Pair a TV service by scanning its QR code or entering a code on another device.
tags: [screens, tv, pairing]
---

# Service pairing

## Name

Service pairing, a full-screen subview of [[screens/tv-settings.screen]], [[screens/tv-home.screen]] and [[screens/livestreams.screen]].

## Description

Use the same screen for every service that issues a TV code. Show the provider’s own approval destination. Keep the viewer’s password off the TV.

## View

```text
STEP 1                              | STEP 2
Open the service                    | Pair this TV
Phone instructions                  | LARGE CODE
[QR]    Manual address              | Approval instructions
                                    | Waiting for approval
--------------------------------------------------------------
[Cancel]             [Open in browser] [Show step-by-step]
```

## Data

Use the pending viewer, service, public code and activation address. Render the QR locally. Never include a polling credential. YouTube uses [[screens/youtube-library.screen#TV connection]]. Plex uses plex.tv/link. Twitch uses its verified activation URL. Jellyfin uses the selected server’s web Quick Connect page and the issued code.

## States

Waiting shows the same code until approval or expiry. Guidance shows numbered instructions on the left and the QR, address and code on the right. When a QR cannot be rendered, retain the manual route. A provider failure or expiry ends this screen and returns to the provider’s recovery action.

## Lifecycle

Open when the service issues a challenge. The provider owns polling. Dismiss on completion, cancellation, Home or viewer change. Ignore late replies.

## Props

Service name, manual address, scan destination, public code, approval instructions and cancellation callback.

## Events

Show steps, return to overview, open the browser, cancel or finish pairing.

## Hooks and callbacks

The browser action opens the same approval link without renewing the challenge. Cancel stops the pending provider operation.

## Behaviours

Changing views keeps the code, remaining lifetime and focused action. New services supply their own values to these two views. The TV never treats opening a link as approval.

## Navigation

Enter from Connected services, Videos, Library or Live. Approval returns to the provider. Back from guidance returns to the overview. Back from the overview cancels.

## Input and accessibility

Left and Right move between actions. OK and pointer activation perform the focused action. Show visible focus and a readable address and code alongside the QR. Announce waiting status in text.

## Covers

- `apps/tv/src/pairing.rs`
- `apps/tv/src/main/kotlin/os/yaai/tv/ServicePairing.kt`
- `apps/tv/src/main/kotlin/os/yaai/tv/HomeActivity.kt`
- `apps/tv/src/main/kotlin/os/yaai/tv/TwitchAccount.kt`
- `apps/tv/src/main/res/layout/service_pairing.xml`
- `apps/tv/src/main/res/layout/pair_instruction.xml`
- `apps/tv/src/main/res/drawable/pair_number.xml`
- `apps/tv/src/test/kotlin/os/yaai/tv/ServicePairingTest.kt`
- `apps/tv/src/main/res/values/pairing.xml`
