#!/usr/bin/env bash
# spec: docs/repo/ci.md#renderer-lab
# spec: docs/tooling/ui-bench.tool.md#commands
set -euo pipefail
[[ ${YAAI_RENDER_LAB:-0} == 1 ]] || exit 0

asset_target=${CARGO_TARGET_DIR:-target}
cargo build --release --locked --target-dir "$asset_target" -p yaai-native
mkdir -p target
evidence=$(mktemp -d target/renderer-lab-XXXXXXXX)
echo "Linux product traces: $evidence"

run_size() {
  local width=$1 height=$2 roi=$3 elements=$4 attempt out phase result
  for attempt in 1 2 3; do
    out="$evidence/${width}x${height}-$attempt"
    result=0
    bin/ui-bench live --app "$asset_target/release/yaai-native" --out "$out" \
      --width "$width" --height "$height" --roi "$roi" --samples 24 --fixed-phase-ms 2 \
      --budget-p95-ns 16666667 --max-missed-refreshes 0 --max-live-elements "$elements" || result=$?
    [[ -f $out/summary.json ]] || return 1
    for phase in focus scroll; do
      jq -e '.environment |
        .cpu == "AMD Ryzen 7 7800X3D 8-Core Processor" and .gpu == "NVIDIA GeForce RTX 3070" and
        .driver == "nvidia-drm 620.73.04" and .renderer == "gles"' \
        "$out/$phase-fakeland.json" >/dev/null || {
          echo "Renderer lab environment differs from the measured baseline: $out/$phase-fakeland.json" >&2
          return 1
        }
    done
    if jq -se 'all(.[]; .validity.valid == true)' "$out/focus-fakeland.json" "$out/scroll-fakeland.json" >/dev/null; then
      return "$result"
    fi
    echo "Invalid compositor measurement: $out" >&2
  done
  return 1
}

failed=0
run_size 800 480 45,70,220,145 27 || failed=1
run_size 1280 720 67,90,245,145 37 || failed=1
run_size 1920 1080 99,140,370,215 37 || failed=1
run_size 3840 2160 193,280,500,300 37 || failed=1
exit "$failed"
