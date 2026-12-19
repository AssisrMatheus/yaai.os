---
description: Former combined projector and input controls.
tags: [screens, tv, old]
superseded_by: '[[screens/tv-settings.screen#Projector and inputs]]'
commit: b471fff8
---

# TV settings: Projector and inputs

On projector hardware or devices with HDMI input, offer Projector and inputs. Recheck connected HDMI passthrough inputs when opening the list and before switching. Route them to the native TV handler or, when no handler is exposed, a fullscreen Android TvView passthrough session. Never capture or decode HDMI frames in the launcher. Release the session on leaving the screen. Also expose available firmware input, projection, correction and focus tools. Warn before starting focus because it can clear a calibrated image. If Android blocks a destination, report the failure and retain Settings. Firmware can restrict individual tools to privileged apps.
