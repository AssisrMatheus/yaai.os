---
name: yaai-tooling
description: Every reusable repository tool under tooling/ and bin/, with commands, options and exit codes. Use when about to run a repeatable command or one-off script, looking for an existing tool, or adding or changing a tool.
tags: [tooling, index]
---

# Tooling

Every reusable CLI under `tooling/` and entry point under `bin/`. Prefer a tool over a one-off `python`, `bash` or
`bun -e` call when a task repeats or its flags would need rediscovering; check this table first and extend an existing
tool before adding a near-duplicate (INV-TOOLING-003, INV-TOOLING-004, INV-TOOLING-005). Register every tool here and
in its `.tool.md` page in the same commit (INV-TOOLING-006), and give every `tooling/` workspace a human `README.md`
(INV-TOOLING-007). CLI output and exit-code rules live in [[best-practices/tooling-cli.rules]].

## Which file to read

| Tool               | Package                  | Language | Does                                                                                                                                   | Read                              |
| ------------------ | ------------------------ | -------- | -------------------------------------------------------------------------------------------------------------------------------------- | --------------------------------- |
| `doc-links`        | `@yaai/doc-links`        | Rust     | Checks code-to-doc links, doc kinds, tool registration and commit-msg drift; lists refs and coverage gaps; injects edges into graphify | [[tooling/doc-links.tool]]        |
| `agent-pick`       | none                     | POSIX sh | Picks one eligible agent family (`codex`, `antigravity`, `claude`) uniformly at random for delegation                                  | [[tooling/agent-pick.tool]]       |
| `lint`             | `@yaai/lint`             | Rust     | Check code and print the governing best-practice rule                                                                                  | [[tooling/lint.tool]]             |
| `test-shard`       | `@yaai/test-shard`       | Rust     | Select timed test files for one CI shard                                                                                               | [[tooling/test-shard.tool]]       |
| `ui-bench`         | `@yaai/ui-bench`         | Rust     | Benchmark focus and scrolling                                                                                                          | [[tooling/ui-bench.tool]]         |
| `gallery`          | `@yaai/gallery`          | Rust     | Inspect Vision across modes, variants, states and locales                                                                              | [[tooling/gallery.tool]]          |
| `playback-runtime` | `@yaai/playback-runtime` | Rust     | Prepare bundled mpv, yt-dlp with EJS and Bun                                                                                           | [[tooling/playback-runtime.tool]] |
| `elgato`           | `@yaai/elgato`           | Rust     | Capture a still, video with audio or sound from the Elgato 4K X                                                                        | [[tooling/elgato.tool]]           |
| `tv-release`       | `@yaai/tv-release`       | Rust     | Build, sign and publish the TV changeset from local main                                                                               | [[tooling/tv-release.tool]]       |
| `tv-remote`        | `@yaai/tv-remote`        | Rust     | Control a paired TV over the home network                                                                                              | [[tooling/tv-remote.tool]]        |
