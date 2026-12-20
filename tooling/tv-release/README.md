# Release yaai.os TV locally

Run `bin/tv-release` for a signed build under `work/tv-release/yaai-tv.apk`.
Use the [TV build prerequisites](../../apps/tv/README.md), pnpm, unzip and authenticated Git and GitHub CLI.
Set `twitchClientId` in the ignored `apps/tv/local.properties`.

Keep a private directory at `~/.config/yaai.os/tv-signing` with mode 0700. Its entries can be symlinks.

- `sdk` points to the Android SDK root.
- `gradle` points to the Gradle 9.4.1 executable.
- `keystore` points to the original TV signing keystore.
- `password` is a 0600 file with the shared store and key password on one line.

Commit a TV changeset on main, then run `bin/tv-release --publish`. It versions the package,
builds, tests, signs and verifies locally, then pushes main and publishes on GitHub regardless of repository visibility.
If interrupted after the version commit, retry with `bin/tv-release --resume` on that commit.
Never delete an existing tag or replace a published APK.
