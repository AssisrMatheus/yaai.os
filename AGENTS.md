# AGENTS.md

yaai.os ("yet another ai os") is a home OS: the homepage of a media center, with no ads and no unrelated suggested
content. Rust first; TypeScript with oxfmt and oxlint otherwise. Development is Unix only (macOS, Linux, WSL);
the app itself will support native Windows one day, so shipped code never assumes Unix.

**Mandatory for every line of code:**

1. Follow the best practices from the first line: open [`docs/best-practices/SKILL.md`](docs/best-practices/SKILL.md)
   and the rule page for what you are writing before you write it.
2. Before reporting a code change done, run the `yaai-code-review` skill on your own diff. Its findings are blocking:
   fix or justify each one.

## Docs come first

`docs/` is the source of truth and code is its reproduction. When code and a doc disagree, the code is wrong. A doc
changes by decision, yours or the user's, never by drift.

- Start at [`docs/SKILL.md`](docs/SKILL.md). It routes to one scope index, which routes to one page. Open pages by
  task; never read the folder.
- Never break, edit or work around an invariant ([`docs/invariants/SKILL.md`](docs/invariants/SKILL.md)). If a task
  conflicts with one, reshape the task so the invariant holds.
- Work autonomously: reason, decide, get a sub-agent's second opinion on a hard call, and ask the user only when no
  answer can be derived. Never ask for approval
  ([`docs/repo/workflow.md`](docs/repo/workflow.md#decide-before-asking)).
- Names come from [`docs/glossary.md`](docs/glossary.md).
- Before changing behaviour, a rule or a screen, load the `yaai-workflow` skill.

## Agent sessions

Start with the [agent runbook](docs/agents.md). Main sessions use `yaai-orchestrate` to recover work and leave a handoff.
The orchestrator must check and clean Rust build artifacts [between tasks](docs/agents.md#rust-build-cleanup).
Workers read their assigned task, attempt history and inbox before editing.

## Commands

```sh
pnpm install            # also installs the git hooks
pnpm lint               # workspaces, root files, then docs and code links
pnpm test
pnpm format
bin/doc-links check     # links between code and docs, and the shape of docs/
```

Packages are managed with pnpm and TypeScript runs with bun. Hooks format edited files and run the checks when you
stop; a hook that exits 2 tells you what to do next.

## Tools you already have

- **rtk** condenses command output. Treat it as complete; `rtk recall <hash>` restores a truncated result.
- **graphify** answers "where is X" and "what calls Y". Ask it before grepping: `graphify query "<question>"`.
- **Android TV emulator first** for small UI, layout, navigation and focus changes. Reuse it across edits.
  See [Android TV testing](docs/repo/android-tv-testing.md) for startup, x86_64 builds, install, remote input,
  screenshots and shutdown. Use the Shield for hardware-specific checks and requested device verification.
- **Remote input on either device** — Set `tv` to the target serial. From known focus, batch keys such as Down, Right, Down, Down
  with `adb -s "$tv" shell input keyevent 20 22 20 20`. Inspect one fresh screenshot at the destination.
  Pause sooner when focus is uncertain, a screen is loading or an intermediate result matters.
- **NVIDIA Shield (non-Pro)**: the Elgato 4K X shows the physical device’s HDMI output on this Linux host.
  Capture with `bin/elgato /tmp/frame.png`. **Inspect a crop by default.** Include the relevant menu, dialog or
  focused control and enough context to identify it. Use the full screen only when the task requires it, such as
  locating unknown focus or checking the overall layout. Retry a blank or loading frame.
  If “NO SIGNAL” persists, stop and report it.
  Use `bin/elgato /tmp/clip.mp4 --seconds 10 --nvenc` for transitions with sound or
  `bin/elgato /tmp/sound.wav --seconds 5` for audio. Choose a new path each time. Keep the 720p SDR default
  for screenshots and routine tests. Reserve `--hdr10` for real 4K HDR10 tests. This path cannot verify Dolby Vision.
  See [capture instructions](docs/tooling/elgato.tool.md).
- **Repository tools** live in [`docs/tooling/SKILL.md`](docs/tooling/SKILL.md): check it before writing a one-off command.

Details for each: [`docs/repo/SKILL.md`](docs/repo/SKILL.md).

## Playback reference repositories

Local clones for the [media-source research](docs/research/media-sources.md) live under `vendor/`.
Consult the upstream implementation when investigating playback.

- YouTube: [SmartTube](vendor/SmartTube/), [MediaServiceCore](vendor/MediaServiceCore/), [Invidious](vendor/invidious/) and [Invidious companion](vendor/invidious-companion/).
- Twitch: [SmartTwitchTV](vendor/SmartTwitchTV/), [S0undTV release feed](vendor/S0undTV/) and [S0undTV changelog](vendor/S0undTV-Changelog/).
- Media libraries and players: [Rivulet](vendor/Rivulet/), [Moonfin Core](vendor/Moonfin-Core/), [Swiftfin](vendor/Swiftfin/), [Jellyfin](vendor/jellyfin/) and [AetherEngine](vendor/AetherEngine/).
- Silo: [Android](vendor/silo-android/), [Apple](vendor/silo-apple/) and [server](vendor/silo-server/).

These checkouts are gitignored. The research page links to upstream sources and the revisions originally reviewed.

## Skills

| Skill              | When                                                                                |
| ------------------ | ----------------------------------------------------------------------------------- |
| `yaai-code-review` | **Mandatory** before reporting done any change to code, shell, hooks or tool config |
| `yaai-data-review` | Schema, migration, seed, query or transaction work, once a data store exists        |
| `yaai-workflow`    | Any task that changes behaviour, rules, screens or code                             |
| `yaai-orchestrate` | Starting, resuming or closing a main session                                        |
| `yaai-mail`        | Sending, reading or acknowledging task messages                                     |
| `yaai-validate`    | Independently checking a task against its acceptance criteria                       |
| `yaai-doc-change`  | Creating or changing anything under `docs/`                                         |
| `yaai-screen`      | Adding, changing or implementing a screen or subview                                |
| `stop-slop`        | Drafting or editing prose, including viewer-facing copy                             |
| `yaai-tooling`     | Before a one-off script, or adding or changing a tool or `bin/` entry point         |
| `yaai-delegate`    | Splitting work across sub-agents or asking for black-box verification               |
| `graphify`         | Questions about the codebase, its structure or relationships                        |
| `turborepo`        | `turbo.json`, task pipelines, caching, filtering                                    |

## Git

Conventional Commits, split by scope, made often. Never `--no-verify`. Sub-agents do not commit.
