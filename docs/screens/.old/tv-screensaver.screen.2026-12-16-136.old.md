---
description: Show NASA images and Dusk scenes while the TV is idle.
tags: [screens, tv]
superseded_by: '[[screens/tv-screensaver.screen]]'
commit: 1ec35984
---

# TV screensaver

A NASA image or a locally rendered [[screens/dusk.screen]] scene against black. Set the clock, title and state in Allo. Local time in the upper right. At lower left, show a music or TV symbol and the current title, with Paused underneath only while paused. Omit absent media.

Show a NASA image or a locally rendered [[screens/dusk.screen]] scene against black. Use Allo for the overlays. Show local time at 95% opacity. Start at the top right. With each new picture or scene, move to the top left, bottom left, bottom right, then repeat from the top right. Keep the clock in place while a replacement loads or fails.
Show the music or TV symbol and title at the bottom left, with Paused underneath only while paused. Omit absent media. Below playback details, show the NASA photo’s photographer and any distinct creator credit when available. Hide the credit for other scenes and uncredited photos. When the clock occupies the bottom left, move the details and credit together to the bottom right.
Choose NASA or Dusk with equal probability on each appearance and each rotation. Either can repeat. For each Dusk scene pick a fresh seed and one of Flow, Orbit, Dunes, Facets or Nebula. Use the active viewer’s primary colour from Settings as the main palette colour. For idle and Preview, read the saved profile colour when the screensaver opens. Add two to five random colours per seed. Keep those colours when focus changes. Apply warmth to the accents so the main colour stays recognisable. On the picker follow the hovered or focused profile without resetting the scene. For Add, use the active colour or theme default. Keep the seed fixed through the dissolve. Vary Bend and Whirl slowly. Let individual stars brighten and dim by at most 2% without moving or changing the rest of the scene. If rendering falls behind, reduce only the animated scene resolution. Keep overlays at interface resolution. With reduced motion show one still frame. If the renderer fails, use NASA. If NASA fails, retry the draw after a delay.
