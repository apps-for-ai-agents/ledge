# Ledge

Godot for AI agents. A 1 MB 2D game engine that plays your level headless and tells the agent why nobody can finish it.

*Not affiliated with the Godot Foundation or the Godot Engine project.*

![Claude Code fixes a level through the ledge MCP server, then the browser build replays the solver's run](docs/demo.gif)

Ledge is a small 2D engine (platformer and top-down) built for agents that write levels. The
agent writes a level as plain text. `ledge check` plays every route with the real physics and
says what is wrong, with coordinates and numbers:

```
$ ledge check demo/sky-v1.lvl
demo/sky-v1.lvl: 28x11 platformer, jump 3.0 tiles, gap 5.8 tiles, run 6.0 tiles/s
  error   unreachable: goal at (22,3) needs a 3.8-tile jump, max is 3.0 (from (18,7))
          fix: lower the goal or add a step so no jump is taller than 3.0 tiles (or set `jump: 3.8`)
  result  NOT beatable
```

After the agent adds a step, the same command prints `beatable in 4.1 s, 3 of 3 coins` and a
winning input sequence. `ledge render` turns that run into a GIF, and `ledge play --web` opens it
in a browser build you can play with the keyboard.

[Try it in the browser](https://mikamika06.github.io/ledge/): it opens on a level nobody can finish, with the checker's verdict on screen.

## Install

Linux x86_64:

```
curl -L https://github.com/mikamika06/ledge/releases/latest/download/ledge-linux-x86_64.tar.gz | tar xz && sudo install ledge-linux-x86_64/ledge /usr/local/bin/
```

macOS, Apple silicon:

```
curl -L https://github.com/mikamika06/ledge/releases/latest/download/ledge-macos-arm64.tar.gz | tar xz && sudo install ledge-macos-arm64/ledge /usr/local/bin/
```

macOS, Intel:

```
curl -L https://github.com/mikamika06/ledge/releases/latest/download/ledge-macos-x86_64.tar.gz | tar xz && sudo install ledge-macos-x86_64/ledge /usr/local/bin/
```

Windows (PowerShell):

```
Invoke-WebRequest https://github.com/mikamika06/ledge/releases/latest/download/ledge-windows-x86_64.zip -OutFile ledge.zip; Expand-Archive ledge.zip .; .\ledge-windows-x86_64\ledge.exe --version
```

From source, with Rust (tested with 1.100):

```
cargo install --git https://github.com/mikamika06/ledge ledge
```

The macOS binaries are not signed. If you downloaded the archive with a browser and macOS refuses
to run `ledge`, clear the quarantine flag with `xattr -d com.apple.quarantine ledge`. The browser
build is compiled into the binary, so there is nothing else to install.

## Numbers

- **918 KB** release binary on macOS arm64 and **1.10 MB** on Linux x86_64, browser build
  included. The Godot 4.8 macOS editor download is 66.3 MB.
- **26 ms** median `check` on an M4 Max over the 20 test and demo levels, all under 1 s (the
  slowest have enemies, moving platforms or several blockers to explain). 46 ms median on a
  shared AMD EPYC 7B13 Linux machine.
- **114,000 to 895,000 headless playthroughs per second** on one core: 26 to 79 million physics
  frames per second, about 900,000 times real time.
- **267 KB** WASM module (113 KB gzipped). `ledge play --web` writes one 170 KB HTML file that
  runs from disk.
- Claude Code fixed the demo level in **5 tool calls and 15 s**, using only the ledge MCP server
  ([transcript](demo/claude-run.txt)).

## MCP config

```json
{
  "mcpServers": {
    "ledge": { "command": "ledge", "args": ["mcp"] }
  }
}
```

Claude Code: `claude mcp add ledge -- ledge mcp`.

Tools: `level_guide`, `level_new`, `level_write`, `level_edit`, `level_read`, `level_check`,
`level_solve`, `level_replay`, `level_render`, `level_import`. Writing and editing tools re-check
the level and return the report, so each edit comes back with its verdict.

## What it finds

| problem | example message |
|---|---|
| goal or item out of jump range | `unreachable: coin at (11,2) needs a 3.2-tile jump, max is 3.0 (from (8,6))` |
| gap too wide | `unreachable: goal at (19,6) needs a 6.2-tile gap jump, max is 5.8 (from (8,6))` |
| softlock | `softlock: after taking the key at (5,11) the player cannot return (dropping from (4,6) into (4,11)-(7,11) is one-way); climbing out needs a 4.8-tile jump, max is 3.0` |
| coins only reachable by giving up | `goal reachable, but only by skipping 1 of 2 coins` |
| spikes, enemies, ceilings, doors on the only path | `the enemy patrolling (5,4)-(14,4) blocks the only path to the goal at (18,4)` |
| a door nobody can open | `the door at (14,6) is never opened: no key is left when the player reaches it` |

Every number comes from re-running the solver with changed physics or a changed map until the
target becomes reachable, not from a geometric guess. `--json` gives the same report for agents.

## Commands

```
ledge check  level.lvl [--json]          play it headless, list what is wrong (exit 1 if anything)
ledge solve  level.lvl [-o trace.txt]    print a winning input sequence, e.g. R31 RJ17 R79
ledge play   level.lvl --inputs "R30 RJ14"   replay inputs, report win or death
ledge play   level.lvl --web             write a single-file browser build and open it
ledge render level.lvl -o shot.png       level with diagnostics marked and the solver's path
ledge render level.lvl -o run.gif        animation of the solver's run
ledge new    -o level.lvl [--mode topdown]
ledge import map.ldtk | map.tmj | map.tmx [-o level.lvl]
ledge mcp                                MCP server on stdio
ledge bench  level.lvl...                check time and playthroughs per second
```

## Level format

```
name: Sky steps
map:
############################
#..........................#
#.....................G....#
#..........o.........####..#
#.........###.......o......#
#...o..............###.....#
#@.........................#
############################
```

`#` solid, `=` one-way platform, `H` ladder, `^` spikes, `@` start, `G` goal, `o` coin, `k` key,
`D` door, `E` enemy, `M` moving platform, `~` and `|` mover tracks. Header keys set jump height,
run speed, mover speed, time limit and whether all coins are required. [AGENTS.md](AGENTS.md) is
the full guide in 129 lines; the MCP tool `level_guide` returns it. LDtk and Tiled maps convert
with `ledge import`.

## How it works

Integer fixed-step physics at 60 steps per second, so a run is a pure function of the level text
and the input bytes. The golden tests (every report, the solver's exact inputs and state counts,
and rendered PNG and GIF files) match byte for byte on macOS arm64, Linux x86_64 and Windows x86_64, and the
browser replays the solver's inputs to the same frame. The solver is a breadth-first search over
physics states with buckets sized from the physics constants. Details and known limits are in
[DESIGN.md](DESIGN.md).

## Not affiliated with Godot

Ledge is not affiliated with, endorsed by or connected to the Godot Foundation or the Godot
Engine project. "Godot" is a trademark of the Godot Foundation and is used here only to compare
size and workflow. Ledge contains no Godot code or assets; its art is drawn in code.

## License

MIT
