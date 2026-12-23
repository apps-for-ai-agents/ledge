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
cp "$root/web/app.js" "$root/web/ledge.wasm" "$root/docs/social-preview.png" "$out/"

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
head = '<title>Ledge: Godot for AI agents, a level checker and MCP server</title>\n<meta name="description" content="Your agent can write a Godot level but cannot play it. Ledge plays the .tscn headless and says which jump is too high, in Godot pixels. One 1.2 MB binary.">\n<link rel="canonical" href="https://mikamika06.github.io/ledge/">\n<meta property="og:type" content="website">\n<meta property="og:site_name" content="Ledge">\n<meta property="og:title" content="Ledge: Godot for AI agents">\n<meta property="og:description" content="A Godot MCP server and CLI that plays your level headless and says which jump is too high, in Godot pixels. Try a level nobody can finish.">\n<meta property="og:url" content="https://mikamika06.github.io/ledge/">\n<meta property="og:image" content="https://mikamika06.github.io/ledge/social-preview.png">\n<meta property="og:image:width" content="1280">\n<meta property="og:image:height" content="640">\n<meta property="og:image:alt" content="Ledge, Godot for AI agents: a Godot 4.8 level marked NOT beatable because the flag needs a 98 px jump and JUMP_VELOCITY -400 rises 85 px">\n<meta name="twitter:card" content="summary_large_image">\n<meta name="twitter:title" content="Ledge: Godot for AI agents">\n<meta name="twitter:description" content="A Godot MCP server and CLI that plays your level headless and says which jump is too high, in Godot pixels. Try a level nobody can finish.">\n<meta name="twitter:image" content="https://mikamika06.github.io/ledge/social-preview.png">\n<meta name="twitter:image:alt" content="Ledge, Godot for AI agents: a Godot 4.8 level marked NOT beatable because the flag needs a 98 px jump and JUMP_VELOCITY -400 rises 85 px">\n<script type="application/ld+json">{"@context":"https://schema.org","@type":"SoftwareApplication","name":"Ledge","description":"Ledge is Godot for AI agents: a Godot MCP server and CLI that plays a .tscn level headless and says which jump is too high, in Godot pixels. Also a small 2D engine with its own level format and a browser build.","applicationCategory":"DeveloperApplication","operatingSystem":"macOS, Linux, Windows","softwareVersion":"0.1.0","fileSize":"1.2 MB","downloadUrl":"https://github.com/mikamika06/ledge/releases/latest","offers":{"@type":"Offer","price":"0","priceCurrency":"USD"},"isAccessibleForFree":true,"license":"https://github.com/mikamika06/ledge/blob/main/LICENSE","codeRepository":"https://github.com/mikamika06/ledge","sameAs":["https://github.com/mikamika06/ledge"],"url":"https://mikamika06.github.io/ledge/","image":"https://mikamika06.github.io/ledge/social-preview.png","screenshot":"https://raw.githubusercontent.com/mikamika06/ledge/main/docs/godot-platformer-demo.png","author":{"@type":"Person","name":"mikamika06","url":"https://github.com/mikamika06"}}</script>\n<style>h1.brand{font-size:inherit;margin:0}h1.brand a{color:inherit;text-decoration:none}h1.brand .sub{color:var(--mute);font-weight:500;letter-spacing:0}</style>'
assert html.count("<title>Ledge</title>") == 1
html = html.replace("<title>Ledge</title>", head)
assert html.count('<span class="brand">Ledge</span>') == 1
html = html.replace('<span class="brand">Ledge</span>', '<h1 class="brand"><a href="https://github.com/mikamika06/ledge">Ledge</a>: <span class="sub">Godot for AI agents</span></h1>')
open(dst, "w", encoding="utf-8").write(html)
PY
touch "$out/.nojekyll"
echo "site in $out: $(ls "$out/levels" | wc -l | tr -d ' ') levels, opens on ${levels[0]%%|*}, fix ${levels[1]%%|*}"
