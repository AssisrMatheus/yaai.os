# UI bench

See how quickly the listbox handles remote input, and catch a change that makes focus or scrolling slower. From the
repository root, try:

```sh
bin/ui-bench run --out /tmp/ui-baseline.json
bin/ui-bench run --baseline /tmp/ui-baseline.json
```

`run` has no renderer, so it measures the logic behind a key press only, not the time until the screen changes. That
figure comes from `capture`, which reads timestamps recorded by a renderer. The
[command reference](../../docs/tooling/ui-bench.tool.md) describes the capture format and the gate.
