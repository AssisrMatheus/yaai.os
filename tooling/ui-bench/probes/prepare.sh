#!/bin/sh
# Materialise the two research manifests outside the active workspace, keeping repository lints.
# spec: docs/research/rendering-performance.md#reproduction
set -eu
if [ "$#" != 1 ]; then
    echo 'usage: sh prepare.sh EMPTY_DIRECTORY' >&2
    exit 2
fi
base=$(CDPATH='' cd -- "$(dirname -- "$0")" && pwd)
repo=$(CDPATH='' cd -- "$base/../../.." && pwd)
mkdir -p "$1"
scratch=$(CDPATH='' cd -- "$1" && pwd)
case "$scratch/" in "$repo/"*) echo 'choose a directory outside the repository' >&2; exit 2;; esac
for section in display meter; do
    dst="$scratch/$section"
    mkdir "$dst"
    cp "$base/$section/"*.rs "$base/$section/Cargo.lock" "$repo/clippy.toml" "$repo/rustfmt.toml" "$dst/"
    cat "$base/$section/Cargo.toml.in" > "$dst/Cargo.toml"
    awk '/^\[/ { use = ($0 ~ /^\[workspace\.lints\./) } use { print }' "$repo/Cargo.toml" >> "$dst/Cargo.toml"
done
