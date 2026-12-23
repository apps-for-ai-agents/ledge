# Writing levels for Ledge

Ledge plays a 2D level headless with fixed-step physics and tells you why nobody can finish it.
Write a level as plain text, run `ledge check level.lvl` (or the MCP tool `level_check`), fix
what it reports, repeat until it says `beatable`.

## File layout

```
name: Sky steps          # optional header lines, `key: value`
mode: platformer         # or topdown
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

Rows are the map. Row 0 is the top line under `map:`. Column 0 is the first character.
Every diagnostic uses `(x,y)` = `(column,row)`. Short rows are padded with `.`.
Comments: `#` lines before `map:`, or `;` / `//` anywhere outside the map.

## Map characters

| char | meaning |
|---|---|
| `.` | empty (a space also works) |
| `#` | solid block |
| `=` | one-way platform: jump up through it, stand on top |
| `H` | ladder: Up/Down to climb; the top of a ladder can be stood on |
| `^` | spikes: touching the lower part of the tile kills the player |
| `@` | player start, exactly one |
| `G` | goal: touching any part of the tile wins |
| `o` | coin (collectible) |
| `k` | key: each key opens one door |
| `D` | locked door: solid until the player touches it holding a key; uses the key up |
| `E` | enemy: walks back and forth; touching it kills the player |
| `M` | moving platform; a run like `MMM` is one platform 3 tiles wide; stand on top |
| `~` | horizontal track for an `E` or `M` next to it (empty space) |
| `|` | vertical track for an `E` or `M` above or below it (empty space) |

Enemies without a track walk along their floor until a wall or a ledge. Platforms without a
track slide along their empty row. A grid mover starts at its own tile, moving right or down.

## Physics (platformer defaults)

- One tile is 16 px. The player is 10 px wide and 14 px tall, so a 1-tile gap or corridor fits.
- `jump: 3` means the player can jump onto a ledge 3 tiles above the floor, not 4.
- Run speed 6 tiles/s. A running jump clears a gap of 5 tiles (measured limit 5.8).
- Holding jump longer jumps higher. Coyote time: a jump still works 0.1 s after leaving a ledge.
- Falling out of the bottom of the map kills. The other map edges are walls.
- Top-down mode: no gravity, move in 8 directions; `=`, `H` and `M` mean nothing there.

`ledge check` prints the limits it used, e.g. `jump 3.0 tiles, gap 5.8 tiles, run 6.0 tiles/s`.

## Header keys

| key | default | meaning |
|---|---|---|
| `name` | | level title |
| `mode` | `platformer` | `platformer` or `topdown` |
| `jump` | `3` | tallest ledge the player can jump onto, in tiles |
| `speed` | `6` | run speed, tiles per second |
| `enemy_speed`, `platform_speed` | `2` | tiles per second |
| `cycle` | auto | seconds for one back-and-forth of the slowest mover |
| `time` | `120` | time limit in seconds; also the search horizon |
| `coins` | `optional` | `all` means the goal only counts once every coin is taken |
| `jump_buffer` | `6` | frames a jump press is remembered before landing (1 = only on its frame) |
| `variable_jump` | `yes` | `no`: releasing jump does not cut the jump, every jump rises fully |

Optional section after the map, for movers with explicit paths:

```
entities:
enemy 5,9 to 12,9 speed 3
platform 3,6 to 3,2 width 3
```

## Reading the diagnostics

```
$ ledge check demo/sky-v1.lvl
  error   unreachable: goal at (22,3) needs a 3.8-tile jump, max is 3.0 (from (18,7))
          fix: lower the goal or add a step so no jump is taller than 3.0 tiles (or set `jump: 3.8`)
  result  NOT beatable
```

Numbers come from re-running the solver with stronger physics until the target becomes
reachable, so `needs 3.8` means: with `jump: 3.8` it works, with 3.0 it does not.

| code | what it means | usual fix |
|---|---|---|
| `goal_unreachable`, `unreachable` | no route reaches it; `needs`/`max` give the jump or gap | lower it, add a step, narrow the gap |
| `goal_blocked_by_spikes` | these spikes sit on every possible route | move them or add a way over |
| `goal_blocked_by_enemy` | every route runs into this enemy | shorten its patrol, add a place to wait |
| `goal_blocked_by_ceiling` | the jump bumps into this ceiling | raise the ceiling |
| `goal_behind_locked_door` | no reachable key opens the door first | place a `k` before the door |
| `softlock` | the player can get stuck alive with no way to the goal | add a ladder, step or lower ledge |
| `goal_not_reached`, `not_reached` | the search hit its limit first; not proof of anything | raise `max_states` |
| `no_floor` | the player falls out of the map at once | add solid tiles under the start |
| `coins_skipped` | the goal is reachable but not with every coin | see the coin lines under it |
| `door_never_opens` | no key is left when the player gets there | add a key or remove the door |

`--json` gives the same report as JSON: `beatable`, `verdict`, `capped`, `time_s`, `coins`,
`diagnostics[]` with `severity`, `code`, `at`, `from`, `needs`, `max`, `fix`, `message`, and
`solution`.
Exit code: 0 clean and beatable, 1 problems found, 2 the file could not be used, 3 unknown.

## Unknown: the search hit its limit

Each search visits at most `max_states` states (default 12,000,000; the peak measured at the
default is about 3 GB of memory). When a search stops there without an answer, the result is
`UNKNOWN (search limit)`, the JSON has `"beatable": null, "verdict": "unknown", "capped": true`
and the exit code is 3. Nothing has been proven: do not change the level on that basis. Raise
the limit (`--max-states 30000000` on the command line, the `max_states` argument of the MCP
tools; memory grows with it) or make the level smaller. Patrolling enemies and moving
platforms are what usually make a level large for the search.

`verdict` is `beatable`, `not_beatable` or `unknown`. A level can be `beatable` with
`capped: true`: the winning run is real, but anything listed as not reached may be reachable.

## Godot scenes

Every command and MCP tool that takes a level also takes a Godot 4 scene (`.tscn`). Ledge reads
the TileMapLayer, the TileSet collision, the player script (JUMP_VELOCITY, SPEED, double jump,
coyote time, jump buffer, jump cut), the project gravity and the instanced scenes, and answers
in the scene's own terms:

```
$ ledge check demo/godot/sky-climb/level.tscn
demo/godot/sky-climb/level.tscn: 30x14 platformer, jump 2.4 tiles, gap 8.4 tiles, run 9.4 tiles/s
  godot   1 cell = 32x32 px of `Ground`, Ledge (0,0) = Godot cell (0,0); JUMP_VELOCITY -400 rises 85 px, SPEED 300 px/s
  error   unreachable: goal at (26,3) needs a 2.8-tile jump, max is 2.4 (from (19,6))
          fix: lower the goal or add a step so no jump is taller than 2.4 tiles (or set `jump: 2.8`)
          godot: `Flag` at Godot cell (26,3), (848,112) px, jumping from (624,224) px; needs a jump rising 97.6 px; JUMP_VELOCITY -400 rises 85 px, JUMP_VELOCITY -430 would do it
  result  NOT beatable
```

- Map coordinates in the report and in `level_read` are Ledge cells; the `godot` line gives the
  offset to Godot cells. One Ledge cell is one tile.
- `level_edit` on a `.tscn` writes the change into the scene: changed cells become tiles, moved
  objects move their nodes, the rest of the file is untouched. Changing the jump is a script
  change: the report names the constant and the value.
- No node named Goal, Exit, Finish or Flag: the farthest coin is used and a note says so. Pass
  `goal` (MCP) or `--goal NODE` / `--goal x,y` to choose.
- Read the notes: they say what was guessed and what was left out (acceleration, slopes, enemies
  with no damage code).

## Inputs (solutions and replays)

A run is a list of tokens: buttons then a frame count, 60 frames per second.
Buttons: `L` `R` `U` `D` `J` (jump), `.` for none. `R30 RJ14 R20 .10` = run right 0.5 s,
jump while running for 14 frames, run 20 more frames, stand 10 frames.

```
ledge solve level.lvl            # prints a winning input sequence
ledge play level.lvl --inputs "R30 RJ14 R20"
ledge render level.lvl -o run.gif   # animation of the solver's run
ledge play level.lvl --web          # play it in the browser
```

## Tips that keep levels beatable

- Leave at least 2 empty rows above any ledge the player must jump from.
- Steps of 1-3 tiles; gaps of 1-5 tiles. Use a ladder `H` for anything taller.
- Every pit the player can fall into needs a way out (ladder, step) or must be deadly (spikes
  or open bottom); otherwise it is a softlock.
- Put each key `k` where it can be reached before its door `D`, and count keys against doors.
- Give enemies room: the player must be able to jump over or wait somewhere out of their path.
- Run `ledge check` after every change; most levels take well under a second.
