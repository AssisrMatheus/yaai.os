# Dusk camera restart

No owner action needed. The user approved discarding the old window's unsaved settings. The restart is complete. Leave the current window running. Any new changes live only in memory.

## Landed and verified

T-131 added the Nebula preset in da0ba98 and independent camera speeds in fd57cf7. T-130 added direct Metal presentation in 8793d26. The development example remains separate from normal app navigation.

The old process exited before the new one started. The Mac capture at `work/dusk/camera-live.png` shows Nebula with Speed selected, Position speed, Zoom speed, Rotation speed and Camera range. The counter measures submissions. Background throttling can bring it down to about 30 fps. The eight release tests passed, including independent camera movement and zero range across all five presets. See `work/dusk/camtest` and the [T-131 log](../tasks/done/T-131-dusk-nebula.md).

## Local state and next steps

At handoff one Dusk process was running, PID 22959. The local executable matched the release build. No Terminal or yaai-native process was running and the old launchd job was unloaded. Keep yaai-native stopped. The checkout was clean before this handoff. No pending builds, delegated work or implementation changes.

If the user requests a restart, check the current process and any unsaved edits first. Build with `cargo build --release -p yaai-native --example dusk`. Close the existing Dusk window and confirm the process exited before launching the release executable directly from the existing shell. Avoid macOS `open` on a bare executable because it creates Terminal windows.
