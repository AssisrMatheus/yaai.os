---
description: Send a command to a paired TV over the private LAN.
tags: [tooling, tv]
---

# TV remote

## Synopsis

```sh
bin/tv-remote 192.168.1.10 status < session-key
bin/tv-remote 192.168.1.10 shell input keyevent 22 < session-key
bin/tv-remote 192.168.1.10 shell am start -a android.settings.WIFI_SETTINGS < session-key
```

## Commands

Use private IPv4 on port 8765 with the one-session TLS key from [[screens/tv-settings.screen#Device controls]] on standard input. Use status, launch PACKAGE, install, navigation keys or Android settings actions. Translate the supported ADB syntax locally. Never execute shell text.

## Options

Use --json for structured output and --help for syntax.

## Exit codes

Zero for accepted requests. One for transport failure. Two for invalid input.

## Output

One result line. No keys or account data.

## Covers

- `bin/tv-remote`
- `tooling/tv-remote/`
