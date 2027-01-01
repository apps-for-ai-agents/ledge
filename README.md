# Ledge: Godot for AI agents

Your agent can write a Godot level, but it cannot play it. Ledge is a Godot MCP server and CLI that
plays the `.tscn` headless and says which jump is too high, in Godot pixels. One 1.2 MB binary; the
Godot 4.8 editor is a 66 MB download.

*Not affiliated with the Godot Foundation or the Godot Engine project.*

![Godot 4.8 shows a scene nobody can finish; Claude Code with the ledge MCP server finds the 98 px jump and fixes the scene; Godot 4.8 replays Ledge's winning inputs and reaches the flag](docs/hero.gif)

A real Claude Code session with only the ledge MCP server: told that players can't reach the
flag, it got the reason from `level_check` (the flag needs a 98 px jump, JUMP_VELOCITY -400 rises
85 px), moved the top platform down one row with `level_edit`, and the scene came back
`beatable`. 3 tool calls, 9 s. The last part is Godot 4.8 itself, playing Ledge's winning inputs
on the fixed scene and reaching the flag with all 4 coins.
([transcript](demo/hero/sky-climb/transcript.md), [scene](demo/godot/sky-climb))

## Try it in 10 seconds

On Godot's own platformer demo (macOS arm64 shown; other platforms under Install):

```
curl -L https://github.com/apps-for-ai-agents/ledge/releases/latest/download/ledge-macos-arm64.tar.gz | tar xz
git clone -q --depth 1 --filter=blob:none --sparse https://github.com/godotengine/godot-demo-projects
git -C godot-demo-projects sparse-checkout set 2d/platformer
./ledge-macos-arm64/ledge check godot-demo-projects/2d/platformer/level/level.tscn
```

```
level/level.tscn: 35x24 platformer, jump 1.7 tiles, gap 3.9 tiles, run 4.7 tiles/s
  godot   1 cell = 64x64 px of `TileMapLayer`, Ledge (0,0) = Godot cell (-12,-11); JUMP_VELOCITY -725 rises 122.1 px (+1 air jump), WALK_SPEED 300 px/s
  note    player: not in this scene; res://game_singleplayer.tscn instances it and adds `Player` at (90,636.5) px, which is used
  note    enemies: enemy.gd and player.gd have no code that hurts the player (no die, damage, health, kill or scene reload), so 3 enemies are left out; Ledge's `E` kills on touch
  note    goal: the scene has no goal (no node named Goal, Exit, Finish or Flag), so the coin farthest from the player, Coins/CoinsHorizontal1/Coin2 at (736,608) px, cell (23,20), is the goal; pick another with --goal NODE
  info    beatable in 10.9 s, 12 of 12 coins
  result  beatable in 10.9 s, 12 of 12 coins
  checked 10270166 states in 3729 ms
```

The clone took 3.9 s and the check 3.7 s on an M4 Max. `ledge render` on the same scene draws
the solver's route through all 12 coins:

![Ledge's render of Godot's 2D platformer demo with the solver's route through all 12 coins](docs/godot-platformer-demo.png)

Change `JUMP_VELOCITY` in `player/player.gd` or move a platform in the editor, and check again.

Or [try it in the browser](https://apps-for-ai-agents.github.io/ledge/play/): it opens on a level nobody can
finish, with the checker's verdict on screen.

## Side by side with Godot

The same model (Claude Code, Opus 5.5) in the same clean harness: a new empty folder, no
CLAUDE.md or memory, the tools Bash, Read, Write, Edit, Glob and Grep, plus Godot 4.8 (headless)
on one side and the ledge binary and MCP server on the other.
([transcripts and outputs](demo/side-by-side/))

| task | Claude Code + Godot 4.8 | Claude Code + Ledge |
|---|---|---|
| Sky Climb: "players can't reach the flag in level.tscn; find out why, then fix the level" | 153 s, $0.18, 8 tool calls. Moved the top platform down one row; estimated the jump at 82 px and "didn't run a test jump" | **8 s, $0.05, 3 tool calls.** The same edit, from "needs 97.6 px, the jump rises 85 px", re-checked: beatable, 4 of 4 coins |
| "Make a 2D platformer where a little explorer climbs a ruined tower ... and make sure a player can actually finish it" | 18.4 min, $2.33, 51 tool calls. A fuller game: 25 coins, checkpoints, a HUD, art drawn in code. It wrote its own input bot to prove the climb can be finished (25 of 25 coins) | **55 s, $0.26, 3 tool calls.** A 26x20 Ledge level with the key, door, moving platform and spike pit, proven finishable (16.6 s, 8 of 8 coins) |

Both fixed Sky Climb scenes were then checked the same way: Ledge's winning inputs, replayed in
Godot 4.8 headless, reach the flag with 4 of 4 coins. Godot made the richer game, and Ledge does
not replace it; what Ledge adds is the answer to "can anyone finish this, and if not, why", in
one call.

![Side by side: Claude Code with Godot 4.8 and with Ledge on the same two tasks](docs/side-by-side.png)

## Without Godot

Ledge is also a small 2D engine of its own (platformer and top-down) with a plain-text level
format, so an agent can write a level from nothing and check it the same way:

```
$ ledge check demo/sky-v1.lvl
demo/sky-v1.lvl: 28x11 platformer, jump 3.0 tiles, gap 5.8 tiles, run 6.0 tiles/s
  error   unreachable: goal at (22,3) needs a 3.8-tile jump, max is 3.0 (from (18,7))
          fix: lower the goal or add a step so no jump is taller than 3.0 tiles (or set `jump: 3.8`)
  result  NOT beatable
```

After a step is added it prints `beatable in 4.1 s, 3 of 3 coins`, and `ledge solve` prints the
winning inputs.
`ledge render` turns that run into a GIF, and `ledge play --web` writes a browser build you can
play with the keyboard or on a phone.

## Install

Linux x86_64:

```
curl -L https://github.com/apps-for-ai-agents/ledge/releases/latest/download/ledge-linux-x86_64.tar.gz | tar xz && sudo install ledge-linux-x86_64/ledge /usr/local/bin/
```

macOS, Apple silicon:

```
curl -L https://github.com/apps-for-ai-agents/ledge/releases/latest/download/ledge-macos-arm64.tar.gz | tar xz && sudo install ledge-macos-arm64/ledge /usr/local/bin/
```

macOS, Intel:

```
curl -L https://github.com/apps-for-ai-agents/ledge/releases/latest/download/ledge-macos-x86_64.tar.gz | tar xz && sudo install ledge-macos-x86_64/ledge /usr/local/bin/
```

Windows (PowerShell):

```
Invoke-WebRequest https://github.com/apps-for-ai-agents/ledge/releases/latest/download/ledge-windows-x86_64.zip -OutFile ledge.zip; Expand-Archive ledge.zip .; .\ledge-windows-x86_64\ledge.exe --version
```

From source, with Rust (tested with 1.100):

```
cargo install --git https://github.com/apps-for-ai-agents/ledge ledge
```

The macOS binaries are not signed. If you downloaded the archive with a browser and macOS refuses
to run `ledge`, clear the quarantine flag with `xattr -d com.apple.quarantine ledge`. The browser
build is compiled into the binary, so there is nothing else to install.

## Numbers

- **85 px against 85.07 px.** The jump of Godot's CharacterBody2D template (JUMP_VELOCITY -400,
  gravity 980) as Ledge computes it from the script, and as Godot 4.8 measured it headless. Ledge's
  winning inputs for the fixed Sky Climb scene, fed to Godot 4.8, reach the flag with 4 of 4
  coins. Method in [DESIGN.md](DESIGN.md#godot-scenes-ledge-importgodot).
- **1.22 MB** release binary on macOS arm64, browser build and Godot importer included. The
  Godot 4.8 macOS editor download is 66.3 MB.
- **20 ms** median `check` over the 24 test and demo levels on an M4 Max; 21 of them under 0.4 s,
  the slowest 4.4 s (a top-down level with patrols, 15 million states). Godot's platformer demo
  checks in 3.7 s.
- **3.4 to 6.0 million physics states a second** searched by `check` (the 7 levels that take
  over 100 ms), and 59 to 89 million physics frames a second when replaying a run, on one core.
- **301 KB** WASM module (130 KB gzipped). `ledge play --web` writes one 219 KB HTML file that
  runs from disk.

## Is Ledge a Godot MCP server?

Yes, for levels. `ledge mcp` gives Claude Code or any other MCP client ten tools that read a Godot 4
`.tscn`, play it headless with the scene's own jump, speed and gravity, say whether it can be
finished and why not, and write the agent's edit back into the scene with the rest of the file
untouched. It is not a Godot plugin: it does not run inside or drive the Godot editor, and it
contains no Godot code. Godot 3 scenes are refused with a message.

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
ledge check  level.lvl|scene.tscn [--json]   play it headless, list what is wrong (exit 1 if anything, 3 if unknown)
ledge solve  level.lvl [-o trace.txt]    print a winning input sequence, e.g. R31 RJ17 R79
ledge play   level.lvl --inputs "R30 RJ14"   replay inputs, report win or death
ledge play   level.lvl --web             write a single-file browser build and open it
ledge render level.lvl -o shot.png       level with diagnostics marked and the solver's path
ledge render level.lvl -o run.gif        animation of the solver's run
ledge new    -o level.lvl [--mode topdown]
ledge import scene.tscn | map.ldtk | map.tmj | map.tmx [-o level.lvl]
ledge export fixed.lvl --into scene.tscn   write a fixed level back into the Godot scene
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
the full guide in 172 lines; the MCP tool `level_guide` returns it. Godot scenes are read directly;
LDtk and Tiled maps convert with `ledge import`.

## How it works

Integer fixed-step physics at 60 steps per second, so a run is a pure function of the level text
and the input bytes. The golden tests (every report, the solver's exact inputs and state counts,
and rendered PNG and GIF files) match byte for byte on macOS arm64, Linux x86_64 and Windows x86_64, and the
browser replays the solver's inputs to the same frame. The solver is a breadth-first search over
physics states with buckets sized from the physics constants. Details and known limits are in
[DESIGN.md](DESIGN.md).

## Not affiliated with Godot

Ledge is not affiliated with, endorsed by or connected to the Godot Foundation or the Godot
Engine project. It reads Godot scene files; it contains no Godot engine code.

## License

MIT
