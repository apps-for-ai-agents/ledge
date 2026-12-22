#!/bin/sh
set -eu
cd "$(dirname "$0")/.."
L=${LEDGE:-$(pwd)/target/release/ledge}
W=${LEDGE_DEMO_DIR:-${TMPDIR:-/tmp}/ledge-demo}
mkdir -p "$W"
cp demo/sky-v1.lvl "$W/sky.lvl"
cd "$W"

say() { printf '\n\033[1m%s\033[0m\n' "$*"; }

say "1. the agent wrote a level"
cat sky.lvl

say "2. \$ ledge check sky.lvl"
"$L" check sky.lvl || true

say "3. the agent adds a 2-tile step at (16,6)-(17,6) over MCP (level_edit), as Claude Code did in demo/claude-run.txt"
printf '%s\n' \
  '{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2025-06-18","capabilities":{},"clientInfo":{"name":"agent-loop","version":"1"}}}' \
  '{"jsonrpc":"2.0","method":"notifications/initialized"}' \
  "{\"jsonrpc\":\"2.0\",\"id\":2,\"method\":\"tools/call\",\"params\":{\"name\":\"level_edit\",\"arguments\":{\"path\":\"sky.lvl\",\"fill\":[{\"x0\":16,\"y0\":6,\"x1\":17,\"y1\":6,\"tile\":\"#\"}]}}}" \
  | "$L" mcp | python3 -c '
import json, sys
for line in sys.stdin:
    m = json.loads(line)
    if m.get("id") == 2:
        print("\n".join(c["text"] for c in m["result"]["content"]))
'

say "4. \$ ledge check sky.lvl"
"$L" check sky.lvl

say "5. \$ ledge render sky.lvl -o sky.gif   (the solver's run)"
"$L" render sky.lvl -o sky.gif

say "6. \$ ledge play sky.lvl --web   (browser build, P replays the solver)"
"$L" play sky.lvl --web -o sky.html ${LEDGE_DEMO_OPEN:---no-open}
echo "files in $W"
