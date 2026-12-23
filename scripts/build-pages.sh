#!/usr/bin/env bash
set -euo pipefail

root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
out="${1:-$root/_site}"

opening="${LEDGE_OPENING:-demo/sky-v1.lvl|Sky steps: goal out of reach}"
opening_fixed="${LEDGE_OPENING_FIXED:-demo/sky-fixed-by-agent.lvl|Sky steps: fixed by the agent}"

levels=(
  "$opening"
  "$opening_fixed"
  "tests/levels/softlock_key.lvl|Key in a pit: softlock"
  "tests/levels/enemy_blocks.lvl|Tunnel guard: enemy blocks the way"
  "tests/levels/beatable_ferry.lvl|Ferry: moving platform"
  "tests/levels/topdown_maze.lvl|Top-down maze"
  "tests/levels/beatable_basic.lvl|Three coins"
)

rm -rf "$out"
mkdir -p "$out/levels"
cp "$root/web/app.js" "$root/web/ledge.wasm" "$out/"

entries=()
for e in "${levels[@]}"; do
  src="${e%%|*}"
  if [ ! -f "$root/$src" ]; then
    echo "build-pages: $src is missing" >&2
    exit 1
  fi
  dst="levels/$(basename "$src")"
  if [ -e "$out/$dst" ]; then
    echo "build-pages: two levels are named $(basename "$src")" >&2
    exit 1
  fi
  cp "$root/$src" "$out/$dst"
  entries+=("$dst|${e#*|}")
done

python3 - "$root/web/index.html" "$out/index.html" "${entries[@]}" <<'PY'
import json, sys
src, dst, *items = sys.argv[1:]
levels = [{"file": f, "name": n} for f, n in (i.split("|", 1) for i in items)]
levels[0]["fix"] = 1
levels[1]["base"] = 0
cfg = json.dumps({"levels": levels}, separators=(",", ":")).replace("</", "<\\/")
html = open(src, encoding="utf-8").read()
tag = '<script id="ledge-levels" type="application/json"></script>'
assert html.count(tag) == 1, "web/index.html must contain the ledge-levels tag once"
html = html.replace(tag, '<script id="ledge-levels" type="application/json">' + cfg + '</script>')
html = html.replace("<title>Ledge</title>", "<title>Ledge: a 2D engine that tells your agent why nobody can finish the level</title>")
open(dst, "w", encoding="utf-8").write(html)
PY
touch "$out/.nojekyll"
echo "site in $out: $(ls "$out/levels" | wc -l | tr -d ' ') levels, opens on ${levels[0]%%|*}, fix ${levels[1]%%|*}"
