#!/bin/sh
set -eu
cd "$(dirname "$0")/.."
root=$(pwd)
L=${LEDGE:-$root/target/release/ledge}
B=${LEDGE_VIDEO_DIR:-${TMPDIR:-/tmp}/ledge-video}
EXE=${CHROMIUM:-$(ls -d "$HOME"/Library/Caches/ms-playwright/chromium_headless_shell-*/chrome-headless-shell-mac-arm64/chrome-headless-shell | tail -1)}
PW=${PLAYWRIGHT_NODE_PATH:-$(npm root -g)/@playwright/mcp/node_modules}
rm -rf "$B"
mkdir -p "$B" docs
cp demo/video/terminal.html "$B/"
"$L" render demo/sky-v1.lvl -o "$B/sky-before.png" --scale 2
"$L" render demo/sky-fixed-by-agent.lvl -o "$B/sky-after.png" --scale 2
"$L" play demo/sky-fixed-by-agent.lvl --web --no-open -o "$B/sky-play.html" --inputs "$("$L" solve demo/sky-fixed-by-agent.lvl 2>/dev/null)"
NODE_PATH="$PW" node demo/video/record.js "$B" "$EXE"
ffmpeg -loglevel error -y -framerate 30 -i "$B/a/%04d.png" -framerate 30 -i "$B/b/%04d.png" \
  -filter_complex "[0:v][1:v]concat=n=2:v=1[v]" -map "[v]" -c:v libx264 -preset slow -crf 18 -pix_fmt yuv420p -movflags +faststart docs/demo.mp4
ffmpeg -loglevel error -y -i docs/demo.mp4 -vf "fps=15,scale=960:-1:flags=lanczos,split[s0][s1];[s0]palettegen=max_colors=96:stats_mode=diff[p];[s1][p]paletteuse=dither=none:diff_mode=rectangle" docs/demo.gif
"$L" render demo/sky-fixed-by-agent.lvl -o docs/sky-run.gif --scale 2
ls -l docs/demo.mp4 docs/demo.gif docs/sky-run.gif
