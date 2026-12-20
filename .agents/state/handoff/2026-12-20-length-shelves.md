# Running time shelves

Open Videos → Home on the Shield and look below Watch later for Short, Medium and Long form content. Reorder them under Settings → Shelf order → Videos. Say so if they should come from another feed or in another order.

T-161 accepted. Account action 56 groups up to three pages of the subscription feed by running time: up to 15:00, above 15:00 and under 48:00, from 48:00. The shelves follow Watch later on Videos → Home only and never page. The household build is installed on the Shield, same version 0.3.1 and certificate. No release was tagged.

Verified on the emulator with a copy of the Shield data. The copy stays in ignored `work/shield/` (`data.tar`, `files/device.sqlite3`, `files/exchange.json`, `no_backup/tv-1.json`) by owner decision: reuse it for signed-in emulator checks and overwrite it when refreshing. The release build is not debuggable, so a refresh installs the matching debug APK on the Shield, reads with run-as and reinstalls the saved APK. The emulator needs a debug build made with `-PprivateTvTest=true` to accept the grant. Captures in ignored work/t161.

Rust tests passed (735, four ignored), Android unit tests and builds passed, doc links clean. `pnpm lint` still exits 2 on the 175 known `.claude/` findings. Not checked: the Shield's own HDMI output, reduced motion and large text on the new rows, which reuse the existing shelf views. No running jobs. Emulator stopped.
