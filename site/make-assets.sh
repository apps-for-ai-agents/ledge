#!/usr/bin/env bash
set -euo pipefail

root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$root"
export RUSTUP_TOOLCHAIN="${RUSTUP_TOOLCHAIN:-1.100.0}"
magick="${MAGICK:-magick}"
tmp="$(mktemp -d)"
trap 'rm -rf "$tmp"' EXIT

cargo build --release -p ledge --bin ledge --example site_hero -j 4
ledge="$root/target/release/ledge"

"$root/target/release/examples/site_hero" "$tmp"
hero="$root/site/static/assets/hero"
mkdir -p "$hero"
read -r aw ah < <(python3 -c 'import json,sys; d=json.load(open(sys.argv[1])); print(*d["atlas_size"])' "$tmp/hero.json")
"$magick" -size "${aw}x${ah}" -depth 8 "rgba:$tmp/atlas.rgba" "PNG8:$hero/atlas.png"
for f in plate poster; do
  "$magick" -size 480x224 -depth 8 "rgba:$tmp/$f.rgba" "PNG8:$hero/$f.png"
done
cp "$tmp/hero.json" "$hero/hero.json"

(cd demo/godot/sky-climb && "$ledge" import level.tscn -o "$root/site/levels/sky-climb.lvl" >/dev/null 2>&1 || true)
cp -R demo/godot/sky-climb "$tmp/fixed"
cp tests/godot/sky-climb-fixed-by-agent.tscn "$tmp/fixed/level.tscn"
(cd "$tmp/fixed" && "$ledge" import level.tscn -o "$root/site/levels/sky-climb-fixed.lvl" >/dev/null 2>&1)
grep -q 'NOT beatable' <("$ledge" check site/levels/sky-climb.lvl || true)
"$ledge" check site/levels/sky-climb-fixed.lvl | grep -q 'beatable in'

finds="$root/site/static/assets/finds"
mkdir -p "$finds"
for f in coin_unreachable gap_too_wide softlock_key coins_skipped enemy_blocks; do
  "$ledge" render "tests/levels/$f.lvl" -o "$tmp/$f.png" >/dev/null
  python3 - "$tmp/$f.png" "$finds/$f.png" "tests/levels/$f.lvl" <<'PY'
import sys
from PIL import Image
src, dst, lvl = sys.argv[1:]
rows = open(lvl).read().split("map:", 1)[1].strip("\n").splitlines()
im = Image.open(src)
w, h = im.size
bar = (h - len(rows) * 32) // 2
im.crop((0, 0, w, h - bar)).save(dst, optimize=True)
PY
done

python3 - "$hero/atlas.png" "$tmp/hero.json" "$root/site/static" <<'PY'
import json, sys
from PIL import Image, ImageDraw
atlas, data, out = sys.argv[1:]
d = json.load(open(data))
e = d["try"]["frames"][0]["f"]
x, y, w, h = d["atlas"][e[0]]
fl = Image.open(atlas).convert("RGBA").crop((x, y, x + w, y + h))
px = fl.load()
bg = "#3f7fcf"
svg = ['<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 20 20" shape-rendering="crispEdges">', '<rect width="20" height="20" rx="4.5" fill="%s"/>' % bg]
for yy in range(h):
    xx = 0
    while xx < w:
        c = px[xx, yy]
        if c[3] == 0:
            xx += 1
            continue
        x0 = xx
        while xx < w and px[xx, yy] == c:
            xx += 1
        svg.append('<rect x="%d" y="%d" width="%d" height="1" fill="#%02x%02x%02x"/>' % (x0 + 3, yy + 2, xx - x0, *c[:3]))
svg.append("</svg>")
open(out + "/favicon.svg", "w").write("".join(svg) + "\n")
for size, k, name, rad in ((48, 2, "favicon-48.png", 11), (180, 8, "apple-touch-icon.png", 40)):
    im = Image.new("RGBA", (size, size), (0, 0, 0, 0))
    ImageDraw.Draw(im).rounded_rectangle((0, 0, size - 1, size - 1), radius=rad, fill=bg)
    im.alpha_composite(fl.resize((w * k, h * k), Image.NEAREST), ((size - w * k) // 2 + k // 2, (size - h * k) // 2))
    im.save(out + "/" + name, optimize=True)
PY

media="$root/site/static/assets/media"
mkdir -p "$media"
python3 - docs/side-by-side.png "$tmp" <<'PY'
import sys
from PIL import Image
im = Image.open(sys.argv[1]).convert("RGB")
for n, b in {"vs-godot-tower": (52, 248, 764, 648), "vs-ledge-tower": (928, 239, 1456, 658), "vs-godot-skyclimb": (52, 1082, 764, 1414), "vs-ledge-skyclimb": (836, 1068, 1548, 1427)}.items():
    im.crop(b).save(f"{sys.argv[2]}/{n}.png")
PY
for n in vs-godot-tower vs-ledge-tower vs-godot-skyclimb vs-ledge-skyclimb; do
  cwebp -quiet -q 86 -m 6 "$tmp/$n.png" -o "$media/$n.webp"
done
ffmpeg -v error -y -ss 0.5 -i docs/hero.mp4 -frames:v 1 "$tmp/session.png"
cwebp -quiet -q 80 -m 6 "$tmp/session.png" -o "$media/session-poster.webp"
echo "site assets written"
