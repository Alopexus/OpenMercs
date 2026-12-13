#!/usr/bin/env bash
# Build the lab's module and copy it beside the page: tools/ik-lab/pkg/ik_lab.wasm.
# CARGO_TARGET_DIR defaults to D:/ik-lab-target (its own, out of the workspace's).
set -euo pipefail
here="$(cd "$(dirname "$0")" && pwd)"
target="${CARGO_TARGET_DIR:-D:/ik-lab-target}"
cd "$here/wasm"
CARGO_TARGET_DIR="$target" cargo build --release --target wasm32-unknown-unknown
mkdir -p "$here/pkg"
cp "$target/wasm32-unknown-unknown/release/ik_lab.wasm" "$here/pkg/ik_lab.wasm"
echo "built $here/pkg/ik_lab.wasm ($(wc -c < "$here/pkg/ik_lab.wasm") bytes)"
