---
description: Show NASA images while the TV is idle.
tags: [screens, tv]
superseded_by: '[[screens/tv-screensaver.screen]]'
commit: pending
---

# TV screensaver

A photograph against black. Set the clock, title and state in Allo. Local time in the upper right. At lower left, show a music or TV symbol and the current title, with Paused underneath only while paused. Omit absent media.
Prefer photographs of planets, moons, stars, galaxies, nebulae and black holes from the NASA Image and Video Library. Rotate subjects across and beyond the Solar System, including Earth. Fetch current renditions directly from the NASA API using visually reviewed astronomy IDs. Exclude people, interiors and laboratories. Allow scientific visualizations of black holes. Keep the previous frame or dark canvas if no image qualifies. Skip images with visible black bars baked into the frame. Require both source dimensions to meet or exceed the active TV output mode, including when the interface renders at a lower resolution. Check decoded bounds even if the catalogue omits dimensions. Never send viewer information.
