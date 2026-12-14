---
description: Show Earth from orbit while the TV is idle.
tags: [screens, tv]
---

# TV screensaver

## Name

Screensaver

## Description

Let the viewer glance at the time and current playback without leaving their place.

## View

A photograph against black. Local time in the upper right. At lower left, show a music or TV symbol and the current title, with Paused underneath only while paused. Omit absent media.

## Data

Fetch Earth views from the NASA Image and Video Library at runtime. Restrict to public domain NASA astronaut photographs from the ISS. Never send viewer information.

## States

Normal, dimmed, screensaver. With no picture, keep the time and media on black. Hold a good frame through network errors.

## Lifecycle

Count inactivity only while the app has focus. Exclude playing or loading video. Allow music and paused playback. Stop on focus loss or video resume. Leave Android power management in charge of sleep.

## Props

Idle delay, dimming, motion preference, local time and playback.

## Events

Input resets the timer. Preview starts immediately. Refresh playback while visible.

## Hooks and callbacks

Discard late photos on dismissal. Keep fetching and decoding off the interface thread.

## Behaviours

When enabled, fade the interface down over the last ten seconds before the chosen delay. Dissolve between ready images over several seconds. Alternate native pixel crops and whole frames with gentle zooms, opposing pans, diagonal drift and moves toward an off-centre detail. Preserve proportions, never magnify past native size or blur. With reduced motion hold a still photograph and omit movement.

## Navigation

Dismiss to the prior focus, including Preview in [[screens/tv-settings.screen]].

## Input and accessibility

Consume the waking key or pointer gesture. Keep text legible over bright scenes. Honour the system clock format.
