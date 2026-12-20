---
description: Sign in with Google to open YouTube Home and use account collections.
tags: [screens, youtube]
---

# YouTube sign-in

## Name

YouTube sign-in, the entry screen of the standalone YouTube proof of concept.
The TV also exposes sign-in in [[screens/tv-settings.screen]] under Connected services → YouTube.

## Description

Connect the viewer's YouTube account to browse collections and manage ratings and Watch later membership.

## View

```text
YouTube
[Sign in]

After a device code arrives:
Verification address and code
[Open Google sign-in]
```

## Data

Display the verification address and user-facing code supplied by Google. Restore the encrypted refresh credential from the device store. Keep access tokens in memory.

## States

Signed out offers sign-in. Pending authorization shows the address and code. Show declined, expired and failed requests with a retry action. Missing OAuth configuration shows the configuration message.

## Lifecycle

Try the saved authorization on entry. On success open Home. If it has been revoked or is absent, offer sign-in. A transient restore or save failure offers retry. Poll at the interval supplied by Google until approval, denial, expiry or exit. Exit releases memory. Explicit sign-out also removes the stored authorization.

## Props

The host supplies the YouTube account worker and a system link handler.

## Events

Sign-in requests a device grant. Approval opens [[screens/youtube-home.screen]] and requests the first page of YouTube TV Home.

## Hooks and callbacks

Open the verification address only when the viewer activates it. Schedule network operations outside rendering and input handling.

## Behaviours

Activate Sign in, then enter the code at the verification address. The address can also be opened on this device. Retry after a failure or an expired code.

### TV connection

After connecting, open [[screens/youtube-channel-picker.screen]] once before continuing. Keep the chosen channel for this viewer until they change it in Settings or disconnect.

Use [[screens/service-pairing.screen]] for SmartTube’s TV activation flow. Show a large user code, the manual address yt.be/activate, and a locally generated QR for https://youtube.com/qr/activate/ followed by the hyphenated code. Scanning pre-fills the code. Offer to open the same link in a browser. Keep polling until approval, cancellation, failure or expiry. Never send the code to an external QR service.

Connect goes directly to Google using [[specs/youtube-source.spec#Device authorization]] (retrieving YouTube TV’s OAuth credentials automatically as SmartTube does). Only if YouTube TV’s OAuth credentials are unavailable and no custom fallback client is saved, open the phone QR handoff ([[screens/service-pairing.screen#Data]]) so the viewer can create and paste their own Google Cloud OAuth Client ID and Client Secret, save it in local SQLite, and continue directly into Google sign-in. Never ask for files or enrollment.

Connect restores this viewer’s account and opens Videos. When there is no valid grant, show the verification address and code directly. Enter the code on a second device. Continue automatically after approval. Cancel or Back stops polling and returns to the YouTube row. Offer retry after failure, denial or expiry. Disconnect requires confirmation and removes only this viewer’s grant.

## Navigation

The standalone launch opens sign-in. Approval opens [[screens/youtube-home.screen]]. Back exits.

## Input and accessibility

Focus starts on the available action. OK, Enter or a click activates it. Escape or remote Back exits. The verification code and address are readable text.

## Covers

- `packages/ui-gpui/src/youtube.rs`
- `packages/ui-gpui/src/youtube/state.rs`
- `apps/tv/src/main/kotlin/os/yaai/tv/HomeActivity.kt`
- `apps/tv/src/main/kotlin/os/yaai/tv/ViewerSettings.kt`
