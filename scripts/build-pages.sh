#!/usr/bin/env bash
set -euo pipefail

root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
out="${1:-$root/_site}"

opening="${LEDGE_OPENING:-site/levels/sky-climb.lvl|Sky Climb, a Godot scene: flag out of reach}"
opening_fixed="${LEDGE_OPENING_FIXED:-site/levels/sky-climb-fixed.lvl|Sky Climb: fixed by the agent}"

levels=(
  "$opening"
  "$opening_fixed"
  "demo/sky-v1.lvl|Sky steps: goal out of reach"
  "demo/sky-fixed-by-agent.lvl|Sky steps: fixed by the agent"
  "tests/levels/softlock_key.lvl|Key in a pit: softlock"
  "tests/levels/enemy_blocks.lvl|Tunnel guard: enemy blocks the way"
  "tests/levels/beatable_ferry.lvl|Ferry: moving platform"
  "tests/levels/topdown_maze.lvl|Top-down maze"
  "tests/levels/beatable_basic.lvl|Three coins"
)

rm -rf "$out"
mkdir -p "$out/levels" "$out/play"
cp "$root/web/app.js" "$root/web/ledge.wasm" "$root/docs/social-preview.png" "$out/"
cp "$root/web/app.js" "$root/web/ledge.wasm" "$out/play/"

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
  entries+=("../$dst|${e#*|}")
done

python3 - "$root/web/index.html" "$out/play/index.html" "${entries[@]}" <<'PY'
import json, sys
src, dst, *items = sys.argv[1:]
levels = [{"file": f, "name": n} for f, n in (i.split("|", 1) for i in items)]
for broken in range(0, 4, 2):
    levels[broken]["fix"] = broken + 1
    levels[broken + 1]["base"] = broken
cfg = json.dumps({"levels": levels}, separators=(",", ":")).replace("</", "<\\/")
html = open(src, encoding="utf-8").read()
tag = '<script id="ledge-levels" type="application/json"></script>'
assert html.count(tag) == 1, "web/index.html must contain the ledge-levels tag once"
html = html.replace(tag, '<script id="ledge-levels" type="application/json">' + cfg + '</script>')
url = "https://apps-for-ai-agents.github.io/ledge/play/"
title = "Play Ledge in the browser: a level nobody can finish"
desc = "Ledge's browser build opens on Sky Climb, a Godot scene nobody can finish, with the checker's verdict on screen. Watch the solver, edit the level, check again."
og_desc = "A Godot scene nobody can finish, with Ledge's verdict on screen. Let the agent fix it, watch the solver, or edit the level and check again."
alt = "Ledge finds the jump that is too high in a Godot level"
img = "https://apps-for-ai-agents.github.io/ledge/social-preview.png"
crumbs = {"@context": "https://schema.org", "@type": "BreadcrumbList", "itemListElement": [
    {"@type": "ListItem", "position": 1, "name": "Ledge", "item": "https://apps-for-ai-agents.github.io/ledge/"},
    {"@type": "ListItem", "position": 2, "name": "Play in the browser", "item": url}]}
head = "\n".join([
    f"<title>{title}</title>",
    f'<meta name="description" content="{desc}">',
    f'<link rel="canonical" href="{url}">',
    '<meta property="og:type" content="website">',
    '<meta property="og:site_name" content="Ledge">',
    '<meta property="og:title" content="Play a level nobody can finish">',
    f'<meta property="og:description" content="{og_desc}">',
    f'<meta property="og:url" content="{url}">',
    f'<meta property="og:image" content="{img}">',
    '<meta property="og:image:width" content="1280">',
    '<meta property="og:image:height" content="640">',
    f'<meta property="og:image:alt" content="{alt}">',
    '<meta name="twitter:card" content="summary_large_image">',
    '<meta name="twitter:title" content="Play a level nobody can finish">',
    f'<meta name="twitter:description" content="{og_desc}">',
    f'<meta name="twitter:image" content="{img}">',
    f'<meta name="twitter:image:alt" content="{alt}">',
    '<link rel="icon" href="../favicon.svg" type="image/svg+xml">',
    '<link rel="icon" href="../favicon-48.png" sizes="48x48" type="image/png">',
    '<link rel="apple-touch-icon" href="../apple-touch-icon.png">',
    '<script type="application/ld+json">' + json.dumps(crumbs, separators=(",", ":")) + '</script>',
    '<script data-goatcounter="https://mikamika06.goatcounter.com/count" async src="https://gc.zgo.at/count.js"></script>',
    '<style>h1.brand{font-size:inherit;margin:0}h1.brand a{color:inherit;text-decoration:none}h1.brand .sub{color:var(--mute);font-weight:500;letter-spacing:0}.legal{margin:0;padding:5px 18px 7px;font-size:11px;line-height:1.35;color:var(--mute);border-top:1px solid var(--line)}@media (max-width:720px){.legal{order:5;padding:4px 12px calc(6px + env(safe-area-inset-bottom))}}</style>',
])
assert html.count("<title>Ledge</title>") == 1
html = html.replace("<title>Ledge</title>", head)
assert html.count('<link rel="icon" href="data:,">') == 1
html = html.replace('<link rel="icon" href="data:,">\n', "")
assert html.count('<span class="brand">Ledge</span>') == 1
html = html.replace('<span class="brand">Ledge</span>', '<h1 class="brand"><a href="../">Ledge</a>: <span class="sub">play a level nobody can finish</span></h1>')
legal = '<p class="legal">Ledge is not affiliated with, endorsed by or connected to the Godot Foundation or the Godot Engine project. It reads Godot scene files; it contains no Godot engine code.</p>'
assert html.count('<footer id="keys"></footer>') == 1
html = html.replace('<footer id="keys"></footer>', '<footer id="keys"></footer>\n' + legal)
open(dst, "w", encoding="utf-8").write(html)
PY

node "$root/site/build.mjs" "$out"
touch "$out/.nojekyll"
echo "site in $out: $(ls "$out/levels" | wc -l | tr -d ' ') levels, the player at play/ opens on ${levels[0]%%|*}, fix ${levels[1]%%|*}"
