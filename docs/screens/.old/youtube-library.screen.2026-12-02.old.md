---
description: Sign in with Google and open a liked video in YouTube.
tags: [screens, youtube]
superseded_by: '[[screens/youtube-library.screen]]'
commit: pending
---

# YouTube liked videos

## Name

YouTube liked videos, a screen.

## Description

The viewer authorises read-only access to their YouTube account and browses their liked videos.
Activating a title opens that video in the system handler for YouTube.

## View

```text
YouTube liked videos
[thumbnail] [title]
[thumbnail] [title]
[Next page]
[Sign out]
```

## Data

Each page contains the titles, thumbnails and watch links of the account's liked videos.
A missing image leaves the title available. The session lasts until sign-out or exit.

## States

Signed out offers sign-in. While awaiting approval, show the verification address and code.
During a request show progress. Ready shows the current page. An empty page explains the absence of items.
A failed request, expired code or denied request offers recovery. Missing configuration points to the required settings.

## Lifecycle

Entry starts signed out. Closing releases the local session and stops polling. Returning from the system player keeps focus on the title.

## Props

The surrounding app provides an authorised YouTube source and the system link handler.

## Events

Sign-in starts a device request. Approval loads the first page. Selecting a video requests its watch link.
Next page requests the continuation. Sign-out releases the account data.

## Hooks and callbacks

The app handles network requests away from input and rendering. Only an explicit activation opens an external link.

## Behaviours

Sign in to display a verification code. Open the displayed address on this device or enter it on another.
Wait for approval, then move through titles. Activate a title to watch. Advance to the next page when available.
Retry a failed operation. Sign out to start another session. Back closes the screen.

## Navigation

The YouTube proof-of-concept launch opens the screen. Verification and playback use the system link handler.

## Input and accessibility

Up and Down move through controls without wrapping. OK or a click activates the focused action.
Back or Escape closes. The active control has a visible outline. Each video control bears its title.

## Covers

- `packages/ui-gpui/src/youtube.rs`
- `packages/ui-gpui/src/youtube/state.rs`
