# Local TV releases

T-116 replaced the hosted TV workflow at c36da61. The ordinary checks remain. The hosted release stopped before versioning and the old release watcher is disabled. Run `bin/tv-release` locally to build or `bin/tv-release --publish` on clean main with a committed TV changeset. The signing directory lives outside Git. See the tool README for prerequisites. Preserve the current signing key.

Changesets consumed tv-device-controls at 55ba4dc. Private stable tv-v0.1.2 points to that commit. Version code 1002, both ARM libraries and the pinned signing certificate verified. GitHub reports the same SHA-256 as the 43,257,715-byte local work/tv-release/yaai-tv.apk. Warm build 1.711 seconds, full publication 27.526 seconds. No device installation this task.

Logs in work/t116 include warm4, publish, final-clippy, final-tests, final-format and fullLint. The workspace has 175 pre-existing lint findings in the linked Emil scripts. Changed files passed lint. Debug outputs below the cleanup threshold were retained.
