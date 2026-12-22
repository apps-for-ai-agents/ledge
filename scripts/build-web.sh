#!/usr/bin/env bash
set -euo pipefail

root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$root"

export RUSTUP_TOOLCHAIN="${RUSTUP_TOOLCHAIN:-1.100.0}"
export CARGO_TARGET_DIR="${CARGO_TARGET_DIR:-$root/target}"

nice -n 10 cargo build --release --target wasm32-unknown-unknown -p ledge-web -j 4

raw="$CARGO_TARGET_DIR/wasm32-unknown-unknown/release/ledge_web.wasm"
out="$root/web/ledge.wasm"
opt="${WASM_OPT:-/opt/homebrew/bin/wasm-opt}"
if [ ! -x "$opt" ]; then
  opt="$(command -v wasm-opt || true)"
fi

if [ -n "$opt" ] && [ -x "$opt" ]; then
  "$opt" -Oz --strip-debug --strip-target-features \
    --enable-bulk-memory --enable-bulk-memory-opt --enable-sign-ext --enable-mutable-globals \
    --enable-nontrapping-float-to-int --enable-multivalue --enable-reference-types \
    "$raw" -o "$out"
else
  echo "wasm-opt not found, copying the unoptimised module" >&2
  cp "$raw" "$out"
fi

size() { wc -c < "$1" | tr -d ' '; }
echo "raw       $(size "$raw") bytes  $raw"
echo "optimised $(size "$out") bytes  $out"
