---
description: Sign in with Google, browse liked videos and watch a selected video natively.
tags: [screens, youtube]
---

# YouTube liked videos

## Name

YouTube liked videos, a screen.

## Description

The viewer authorises read-only access to their YouTube account and browses their liked videos.
Activating a title replaces the library with native playback inside the same app window.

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
A missing image leaves the title available. Authorization survives exit until sign-out or provider revocation.

## States

Signed out offers sign-in. While awaiting approval, show the verification address and code.
During a request show progress. Ready shows the current page. An empty page explains the absence of items.
A failed request, expired code or denied request offers recovery. Missing configuration points to the required settings.
While a video is opening or playing, retain its page and selection and prevent duplicate activation. Show the picture in place of the list; before the first frame, show the opening status. A click on the picture pauses or resumes; the pointer indicates that action.
A playback failure keeps the page and selected row, explains the player requirements and offers retry by selecting a title again.

Fit the entire picture within the available playback area on every window resize, preserving its aspect ratio at the largest possible size. Center the picture, leaving unused space on either axis rather than cropping or stretching it.

## Lifecycle

Entry restores saved authorization and loads the first page if available; otherwise offers sign-in. A transient restoration failure offers retry. Closing retains saved authorization, stops polling and cancels active playback.
Returning from native playback keeps the page, artwork and focus on the title.

## Props

The surrounding app provides an authorised YouTube source, a native playback adapter and the system link handler for device verification.

## Events

Sign-in starts a device request. Approval loads the first page. Selecting a video requests native playback.
Player completion restores the list; player failure shows recovery without dropping the page.
Next page requests the continuation. Sign-out deletes saved authorization before reporting completion.

## Hooks and callbacks

The app handles network and playback work away from input and rendering. Only explicit activation starts playback or opens verification.

## Behaviours

Sign in to display a verification code. Open the displayed address on this device or enter it on another.
Wait for approval, then move through titles. Activate a title to watch. Advance to the next page when available.
Retry a failed operation. Sign out to start another session. Back closes the screen.
In playback, OK pauses or resumes, Left/Right seek, Up/Down change volume and Back returns to the selected title.

## Navigation

Opening the app without arguments opens this MVP screen. Verification uses the system link handler; playback stays inside the app window.
Moving the pointer over a video reveals [[screens/youtube-playback-controls.screen]].

## Input and accessibility

Up and Down move through controls without wrapping. OK or a click activates the focused action.
Back or Escape closes. The active control has a visible outline. Each video control bears its title.

## Covers

- `packages/ui-gpui/src/youtube.rs`
- `packages/ui-gpui/src/youtube/state.rs`
- `packages/ui-gpui/src/youtube/playback.rs`
