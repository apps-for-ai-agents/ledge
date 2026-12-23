#!/bin/sh
set -eu
here=$(cd "$(dirname "$0")" && pwd)
repo=$(cd "$here/../.." && pwd)
tools=${HERO_TOOLS:-/work/ledge-hero/.tools}
take=${1:-$here/take}
cut=${2:-$here/cut.json}
out=${3:-$here/out}
if [ ! -x "$tools/venv/bin/python" ]; then
  python3 -m venv "$tools/venv"
  "$tools/venv/bin/pip" install -q pyte==0.8.2 pillow fonttools
fi
if [ ! -f "$tools/fonts/fonts/ttf/JetBrainsMono-Regular.ttf" ]; then
  mkdir -p "$tools/fonts"
  curl -sL -o "$tools/fonts/jbm.zip" https://github.com/JetBrains/JetBrainsMono/releases/download/v2.304/JetBrainsMono-2.304.zip
  (cd "$tools/fonts" && python3 -c "import zipfile; z = zipfile.ZipFile('jbm.zip'); [z.extract(n) for n in z.namelist() if n.startswith('fonts/ttf/JetBrainsMono-')]")
fi
(cd "$repo" && cargo build --release -p ledge)
export HERO_FONT_DIR="$tools/fonts/fonts/ttf"
"$tools/venv/bin/python" "$here/compose.py" build --take "$take" --cut "$cut" --ledge "$repo/target/release/ledge" --out "$out"
"$tools/venv/bin/python" "$here/compose.py" review --out "$out"
