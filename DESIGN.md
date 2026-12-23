# Ledge design

The code has no comments by project rule. This file explains how the parts work and why.

## Crates

| crate | what | deps |
|---|---|---|
| `ledge-core` | level format, physics, solver, diagnostics, input traces | none |
| `ledge-render` | software rasterizer, pixel font, PNG and GIF encoders | core, `miniz_oxide` (PNG only, optional) |
| `ledge-import` | LDtk and Tiled (JSON and TMX) to level text | core, `serde_json`, `miniz_oxide` |
| `ledge` | the CLI and the MCP server | all of the above |
| `ledge-web` | WASM module for the browser build, raw `extern "C"` exports | core, render without PNG |

`ledge-core` has no dependencies so the same code runs in the CLI, the MCP server, the tests
and the browser. It never reads the clock (`std::time::Instant` panics on `wasm32`); callers
time it.

## Units and determinism

All physics is integer. One tile is 4096 units (16 px), one pixel 256 units. The simulation runs
at a fixed 60 steps per second; one input byte per step (`L=1 R=2 U=4 D=8 J=16`). There is no
floating point inside a step, no randomness and no wall clock, so a run is a pure function of
(level text, input bytes). Golden files produced on macOS (arm64) match byte for byte on Linux
(x86_64), and the browser build replays the solver's inputs to the same frame.

Physics constants are derived from the level header:

- `jump` (tiles) is the tallest ledge the player can land on. The apex rise is set to
  `jump + 0.25` tiles so a ledge of exactly `jump` is reachable and `jump + 1` is not.
  The apex is reached after 23 frames; gravity `g = 2*rise/23^2`, take-off speed `v0 = g*23`.
- Releasing jump early cuts upward speed to `v0/4` (variable jump height). Terminal fall speed
  is `v0`. Coyote time and jump buffering are 6 frames each.
- `speed` (tiles/s) sets the run speed; with the defaults the longest gap is 5.8 tiles.
- Climb speed is 4 tiles/s; ladders are grabbed with Up/Down, and the top of a ladder is a floor.
- The player box is 10x14 px (10x10 top-down). A spike tile only hurts in its lower 10 px, so
  touching the side of a spike tile from above does not kill.
- Map edges are walls on the left, right and top; in platformer mode falling out of the bottom
  kills.

Movers (enemies, moving platforms) are functions of time, not state: position = f(frame).
Each mover ping-pongs along its track; its period is snapped so all periods divide one level
cycle (`cycle` header, or automatically the longest natural period rounded up to 2 s). That
makes the world periodic, which the solver exploits.

## Level format

See `AGENTS.md`, which is written for the agent and is what the MCP tool `level_guide`
returns. Parsing never fails silently: every problem becomes a note with a line number and a
code (`bad_char`, `no_start`, `ragged`, ...). Errors stop the check; warnings are reported
alongside the result.

## Solver

The solver is a breadth-first search over frames of the real physics, from the spawn state,
with each frame expanding into a small set of button combinations (left, right, none, each with
or without jump; plus up/down near ladders; eight directions top-down). Every node stores the
exact physics state, so a path through the tree replays to exactly the same frames.

The state space is made tractable by deduplicating on a coarse key while keeping the exact
state as the representative:

- Buckets come from the physics: the x bucket is the largest power of two below the run speed,
  y below the climb speed, vertical speed below gravity. Two states in the same bucket are close
  enough that one frame of input separates them.
- Airborne states use one-coarser buckets and two-frame steps. Jump release is only tried after
  0, 2, 6, 10 or 16 frames of holding, which covers the jump heights that matter.
- Time is only part of the key near a mover (inside the zone a jump can reach from its track),
  quantised to 8 frames of the level cycle. Away from movers the world is static, so time is
  dropped and waiting is pruned.
- A successor landing in its parent's bucket is kept as an unregistered chain node instead of
  being dropped, so slow motion (climbing, creeping into a gap) still makes progress.

Searches stop at the level time limit or at `max_states` nodes (`--max-states`, MCP
`max_states`; default 12,000,000, 2,500,000 in the WASM build, whose address space is smaller).
The same limit applies to the base search and to every probe; the coin-subset backup search
gets three fifths of it.

A search that stops at the limit proves nothing about what it did not reach. If the base
search is capped, or a probe is capped before reaching its targets, no probe runs after it and
every unreached target is reported as a `not_reached` warning instead of a cause. Without a
winning run the verdict is then `unknown` (`beatable: null`, exit code 3). A winning run that
was found stays `beatable`, with `capped: true`; coin-trap and door claims that would need the
full graph are dropped.

### Choosing the default limit

Method: release build, `/usr/bin/time -l ledge check <level> --max-states N`, maximum resident
set size, Apple M4 Max with 36 GB, one heavy job at a time. The target was to stay within about
4 GB. Levels: a 120x24 platformer with 8 walkers and 3 moving platforms (plus two variants,
jump 9 and speed 18), a 400x60 platformer, a 26x16 top-down map with two patrols,
a 60x16 platformer with movers, and an open 120x60 top-down room with 20 patrols.

| level | N = 2.5 M | N = 5 M | N = 8 M | N = 12 M |
|---|---|---|---|---|
| 120x24 movers | 566 MB, 0.9 s | 1204 MB, 2.1 s | 2088 MB, 3.4 s | 3001 MB, 7.4 s |
| 120x24 movers, jump 9 | | 1199 MB, 2.3 s | 1866 MB, 3.7 s | 2452 MB, 4.7 s |
| 120x24 movers, speed 18 | | 1199 MB, 2.1 s | 2396 MB, 4.6 s | 2848 MB, 5.8 s |
| 400x60 (search completes) | 219 MB, 0.4 s | 216 MB, 0.4 s | 216 MB, 0.4 s | 216 MB, 0.4 s |
| 60x16 movers | 693 MB, 1.0 s | 1328 MB, 1.7 s | 1331 MB, 1.7 s | 1328 MB, 1.8 s |
| 26x16 top-down, two patrols | 281 MB, 0.6 s | 425 MB, 1.3 s | 577 MB, 2.2 s | 2363 MB, 4.6 s |
| 120x60 top-down, 20 patrols | | 466 MB, 3.5 s | 738 MB, 5.8 s | 1298 MB, 8.0 s |

The worst peak at 12 million was 3.0 GB, which leaves about 1 GB for levels with denser graphs
than these, so 12 million is the default. At that limit the 26x16 map and the 120x24 level are
found beatable (3.1 GB at 16 million and 5.6 GB at 30 million on the 26x16 map).

On an M4 Max (`ledge bench`, median of 5 runs each, release build) the 24 test and demo levels
check in 0-4378 ms, median 20 ms; 21 of them take under 0.4 s and the slowest are two top-down
levels with patrols (1.8 s and 4.4 s, 7.4 and 15.1 million states). Godot's own 2D platformer
demo (`level/level.tscn`, 35x24 cells) checks in 4.7 s with a 2.6 GB peak. The search visits 3.4
to 6.0 million states per second on the 7 levels that take over 100 ms. `bench` also replays
each winning run in a loop: 59 to 89 million physics frames per second on one core (128,000 to
1,020,000 replays of that one run per second, so this number depends only on the run's length).
`ledge-core` is built at `opt-level = 3` even in the size-optimised release profile: it is
2-3x faster than `z` for about 50 KB of binary.

After a win is found the trace is simplified: jump presses that are not needed are removed,
one-frame wiggles are flattened, and short idle gaps are filled with the next direction, each
change accepted only if the run still wins with the same coins in no more frames.

## Diagnostics

`check` runs one full search that records the edge list, then answers questions on that graph:

- **Beatable**: is any winning state reachable. The shortest win is the solution.
- **Coins**: a greedy route visits reachable coins in order of first reach and verifies each leg
  with a fresh search from the exact state; if that fails, a search over coin subsets. Coins never
  touched are `unreachable`; coins that can be touched but not on any winning run are
  `coins_skipped` with a `coin_route` or `coin_softlock` reason.
- **Softlocks**: reverse reachability from winning states marks every state that can still win.
  States that cannot, but are alive and not falling to certain death, are grouped (union-find
  on the edges between them). Each group is confirmed by a probe search from one of its exact
  states, described by the edge that entered it (taking a key, dropping from a ledge, passing a
  door) and measured: the jump that would be needed to climb out.
- **Why unreachable**: for the goal and each unreachable item the solver is re-run on changed
  worlds, and the change that makes it reachable is the explanation. In order of preference:
  an extra key (locked door), removing a spike cluster on the path, removing an enemy, removing a
  ceiling run the player bumped into, and finally the smallest jump or run speed that works,
  found by bisection between 1x and 3x. The number in `needs a 3.8-tile jump, max is 3.0` is
  that bisection's result, not a geometric estimate, so it includes air control, ceilings and
  the take-off spot. The `from` coordinate is the last standing tile the real player can reach
  before the impossible move.
- **No floor**: in platformer mode, if the player never stands or climbs anywhere and falls
  out of the map, that is the only reachability diagnostic.
- **Walled off** (top-down): if nothing else explains it, the search is re-run with all enemies
  and moving platforms removed. If that reaches the target, movers are restored one at a time
  while it stays reachable, and the ones that cannot be restored are named as the blockers. Only
  if it still fails is the target called walled off.
- **Nothing helps**: the nearest reachable tile to the target is reported.

Each check has a budget of 90 probe searches; the report says how many states and searches were
used.

## Traces

Inputs are written as run-length tokens: `R30 RJ14 .5` (buttons then frame count, `.` for none).
`trace::decode` also accepts `R*30` and `R:30`. The solver's trace, `ledge solve`, the MCP tools,
the GIF renderer and the browser build all use the same encoding.

## Tests

- `crates/ledge-core/tests/golden.rs`: every `tests/levels/*.lvl` is checked and compared byte
  for byte with its `.expect` file (`LEDGE_BLESS=1` rewrites them). The file holds the text
  report, the replay result, the solver's exact input sequence and the number of states and
  searches, so any change in physics or search order shows up. Each beatable level's solution is
  replayed in the real physics and must win with the reported coins; the file name sets the
  expected verdict and diagnostic code. `.gitattributes` keeps these files LF on every platform.
- `crates/ledge/tests/cli.rs` renders `demo/sky-v1.lvl` to PNG and the fixed level's run to GIF
  and compares the bytes with `tests/render/`, and drives the CLI and a full MCP session.
- `crates/ledge-core/tests/props.rs`: proptest generates random bordered levels in both modes;
  any solution must replay to a win with the same frames and coins, the trace must survive
  encode/decode, check must be deterministic, and the player must never end a frame inside a
  wall.

## Renderer (`ledge-render`)

Frames are palette-indexed, one byte per pixel into a fixed 32-colour palette, so the same
frame feeds the PNG encoder, the GIF encoder and the browser (via `to_rgba`). Everything is
drawn in code, procedurally or from small pixel maps written as strings where each character
names a palette colour; no image files are loaded. Solid tiles are 12x8 bricks with a lit top
edge when open above; one-way tiles are planks; ladders, spikes (sized to the kill box), coins,
keys, doors, the goal pennant, enemies (eyes follow their direction), moving platforms and the
player (standing, jumping and climbing poses; a top-down variant) are pixel maps. Marks for
diagnostics are coloured boxes with a label plate that flips to stay inside the frame; errors add
a corner badge so the tile stays visible. Text uses a 5x7 pixel font with 57 glyphs.

PNG output is 8-bit indexed (colour type 3) with a 32-entry palette, filter 0, zlib by
`miniz_oxide` at level 9 and a small bitwise CRC32. GIF output is GIF89a with a global
32-colour table and a loop block; after the first frame each frame covers only the bounding box
of changed pixels, and pixels go through a hand-written LZW encoder (minimum code size 5, a
4096x32 child table instead of a hash map). `render_run` adds a trail dot every 3 physics frames
and holds the last frame for about a second.

## Importer (`ledge-import`)

The importer turns LDtk and Tiled maps into Ledge text by deciding one map character per tile,
and records each decision in `notes`. An explicit `ledge` value always wins: a field on an LDtk
entity, a property on a Tiled tile, tileset, layer or object, or an LDtk IntGrid value whose
identifier is itself a map character. Otherwise names are split into words (case and plurals
folded) and matched: wall/ground/solid/block/terrain/collision `#`; platform/one-way `=`;
ladder `H`; spike/hazard/lava/death `^`; player/hero/start/spawn `@`; goal/exit/finish/flag `G`;
coin/gem/collectible/pickup/item `o`; key `k`; door/lock/gate `D`; enemy/mob/monster/slime `E`;
moving platform/elevator `M`. Layers named background, foreground, decor, parallax or sky are
skipped, and a tile layer that is solid only by name but covers nearly the whole map is read as
floor. LDtk entities sit on their grid cell; Tiled objects sit on the tile under their centre.
An LDtk point field or a Tiled polyline becomes an `entities:` path when straight, a grid mover
otherwise. When two things land on one tile the more important one wins (start/goal, door/key,
coin, enemy, spikes, ladder, platform, solid). The result always re-parses; a missing start or
goal becomes a note. Supported inputs: LDtk JSON (also with separate `.ldtkl` level files),
Tiled JSON and TMX with CSV, base64, zlib and gzip data, external tilesets, templates and
infinite maps. Not supported: non-orthogonal maps, zstd, per-tile collision shapes, rotation.

## Browser build (`ledge-web`, `web/`)

`crates/ledge-web` compiles `ledge-core` and `ledge-render` (without PNG) to a
`wasm32-unknown-unknown` module with no imports and no wasm-bindgen: plain `extern "C"` exports
work on one global state in a `thread_local` cell (level, player state, last report, solution,
replay inputs, RGBA buffer). Text goes in through `alloc`/`load`; results come back as pointer and
length into the exported memory. `scripts/build-web.sh` builds it and runs `wasm-opt -Oz`
(267 KB, 113 KB gzipped).

`web/app.js` steps the game at a fixed 60 Hz on `requestAnimationFrame` with an accumulator.
Each step's button byte comes from held keys plus keys tapped since the last step, so a keyboard
run is the same byte stream `ledge play --inputs` replays, and the solver's inputs replay to the
same frame as in the CLI. Hovering a diagnostic marks its tile and its take-off tile.

**Touch.** On coarse pointers or screens up to 720 px wide (and after any touch on other screens)
an on-screen pad appears: left, right, up, down and jump; top-down levels hide jump. The pad
listens to pointer events and keeps one entry per pointer id, so run and jump can be held with two
thumbs, and a thumb can slide from one button to the next. Each pressed button adds a `Touch*`
code to the same `held` set the keyboard fills, so touch runs produce the same byte stream as
keys. The pad, the stage and the canvas set `touch-action: none` and the page has no scroll, so
playing never scrolls or zooms the page. Pressing the pad after a win or a death restarts.

**Drawing and camera.** `render()` returns RGBA for the whole level at 16 px per tile. It is put
into an offscreen canvas (only the visible window is copied, straight from wasm memory) and drawn
with smoothing off onto the visible canvas, whose backing store is in device pixels. The scale is
the largest that fits, but never smaller than a minimum tile size: `clamp(stage width / 30, 12,
24)` CSS pixels, so at most about 30 tiles across. On screens under 2x density the scale is a
whole number of device pixels per level pixel, so pixels stay even; at 2x and above it may be
fractional, which nearest-neighbour hides at that density. When the level is larger than the
view at that scale, a camera follows the player with a dead zone (12% of the view across, 14%
down) and an exponential ease, clamped to the level edges and snapped to whole level pixels.
Before the player's first input the camera shows the first error, and hovering a diagnostic pans
to it. On narrow screens the stage hugs the canvas (at most half the screen height) so the verdict
sits right under the level and the pad sits at the bottom of the screen.

**Checking off the main thread.** The page compiles the module once and posts the
`WebAssembly.Module` to a dedicated worker created from a Blob URL (the worker source is a
function in `app.js`, so the single-file page needs no second file). The worker instantiates its
own copy, runs `load` and `check` on the level text and posts back the report JSON, the solution
bytes and the time. The page then hands the diagnostic marks and the solution to its own instance
with `adopt` (marks as one text line per diagnostic: severity, tile, take-off tile, code). A check
is numbered; switching levels terminates a running worker and ignores late answers, so a slow
check never blocks play or the next level. The first frame is painted before any check starts. If
workers are unavailable the check runs on the page after the first paint, as before.

**Verdict and the agent's fix.** Under the canvas a verdict strip shows `not beatable`, `beatable`,
`unknown` (a report with `beatable: null` or `verdict: "unknown"`) or `level has errors`, and the
first error's message. The Pages build marks one level pair: the opening level carries `fix`
(the index of the fixed level) and the fixed level carries `base`. On a level with `fix` the strip
shows "Let the agent fix it" (also `F`). It loads the fixed level, diffs its map against the base
level (connected groups of changed tiles; a tile that disappears in one place and appears in
another is a move; header keys that only restate a default are ignored), outlines the changed
tiles on the canvas, and writes one line such as "the agent added a 2-tile step at (16,6)". The
check turns the strip green and the solver's run plays with its trail. `scripts/build-pages.sh`
takes the pair from `LEDGE_OPENING` and `LEDGE_OPENING_FIXED` (`path|menu name`), defaulting to
`demo/sky-v1.lvl` and `demo/sky-fixed-by-agent.lvl`.

`ledge play --web` writes one self-contained HTML file: it fills three empty script tags in
`web/index.html` (`ledge-wasm` with the base64 of the raw-deflated module and
`data-deflate="raw"`, `ledge-level` with the base64 level text, `ledge-inputs` with an input
string) and inlines `app.js`. The page inflates the module with `DecompressionStream`. The CLI's
`build.rs` deflates `web/ledge.wasm` at build time, which saves about 170 KB of the CLI (1.22 MB on macOS arm64).

## CLI and MCP server (`ledge`)

The CLI is a thin layer over the core: `check`, `solve`, `render`, `play`, `new`, `import`,
`mcp`, `bench`, `legend`. Exit codes: 0 beatable with no errors, 1 problems found, 2 unusable
input, 3 unknown (search limit).

Each command has a fixed list of flags (`COMMANDS` in `main.rs`) and a number of positional
arguments; flags that take a value are listed once in `TAKES`. Anything else fails before any work
with exit code 2: an unknown flag names the closest known flag of that command (optimal string
alignment distance up to a third of the length, or a prefix), or the command it belongs to, or the
flags the command takes; a value flag at the end says it needs a value; `--json=1` says the flag
takes no value; a second level file is rejected. Unknown commands get the same suggestion.
`--help` after any command prints the usage.

`ledge play --web` writes the page and opens it only when asked to or when a person is clearly
there: `--open` always opens, `--no-open` never does, and otherwise it opens only if standard
output is a terminal, `CI` is unset and (on Linux) `DISPLAY` or `WAYLAND_DISPLAY` is set. An
agent running the CLI through a tool, or anything under the MCP server, has piped output and gets
the file name instead of a browser window.

`ledge mcp` speaks MCP over stdio: newline-delimited JSON-RPC 2.0, `initialize` (protocol
versions 2024-11-05 to 2025-11-25), `ping`, `tools/list`, `tools/call`, empty resource and
prompt lists. Tools: `level_guide` (returns AGENTS.md, compiled in), `level_new`, `level_write`,
`level_edit` (tile sets, rectangle fills, row replacement, header keys, resize; the file is
re-serialised, so comments are dropped), `level_read` (with a coordinate ruler), `level_check`,
`level_solve`, `level_replay`, `level_render` (PNG returned inline as an image) and
`level_import`. Writing and editing tools re-check the level and return the report, so an agent
sees the effect of each edit without another call. Reports are returned both as text and as
`structuredContent` JSON. Tool failures come back as `isError` results; unknown tools and
methods as JSON-RPC errors.

## Continuous integration and releases

`.github/workflows/ci.yml` builds and runs every test on Linux and Windows (and macOS for public
repositories), smoke-tests the binary, builds the WASM module and the Pages site.
`release.yml` runs on `v*` tags and publishes `ledge-linux-x86_64.tar.gz` (static musl build),
`ledge-windows-x86_64.zip`, `ledge-macos-arm64.tar.gz` and `ledge-macos-x86_64.tar.gz` with
`SHA256SUMS.txt`; the release notes are the matching `CHANGELOG.md` section plus the checksums.
`pages.yml` publishes the browser build with a menu of demo levels (`scripts/build-pages.sh`);
the first level is the broken demo level, so the page opens on its diagnostic. It runs on pushes
to `main`, on the `public` event (the moment the repository becomes public) and by hand; while
the repository is private the build is skipped. Pages must be set to deploy from GitHub Actions
once in the repository settings.

## Godot scenes (`ledge-import::godot`)

`ledge check`, `solve`, `render` and `play` and the MCP tools take a Godot 4 text scene (`.tscn`)
as well as a `.lvl` file. The scene is converted to a level in memory, checked like any level, and
the report is translated back into the scene's own names and pixels.

**What is read.** The scene, every scene it instances (`[ext_resource]` of type PackedScene,
whose nodes are grafted into the tree with the instance's position and overrides), external and
embedded TileSets, the player's GDScript and `project.godot` (gravity
`physics/2d/default_gravity`, default 980; physics ticks, default 60; the main scene and
`config/name`, which becomes the level name when the scene is the main scene). A Godot 3 scene
(`format=2`) is refused with a message saying to open and save it once in Godot 4.

**Tiles.** A `TileMapLayer` stores its cells in `tile_map_data`, a PackedByteArray: a 2-byte
format version, then 12 bytes per cell, little-endian: x and y (i16), source id, atlas x, atlas y
and alternative tile (u16 each). Godot 4 `TileMap` nodes (`layer_N/tile_data`) are read too. One
Ledge cell is one tile of the main layer; the top-left used cell becomes Ledge (0,0), and the
report prints the offset (`Ledge (0,0) = Godot cell (-12,-11)`). A tile is solid when its TileSet
tile has a physics polygon, a one-way polygon gives `=`, and a custom data layer named `ledge`
overrides both. A tile layer with no collision at all is read as walls by name only, with a
`guess:` note.

**Objects.** Every node is classified by the same word rules as the LDtk and Tiled importer,
applied in this order: node name, group, scene file, scene root name, `class_name`, script file.
The player is the `CharacterBody2D` whose script reads input, also when it is instanced from
another scene (Godot's platformer demo adds it in `game_singleplayer.tscn`). Coins, keys, doors
and the goal (a node named Goal, Exit, Finish or Flag) come from the word rules, bodies moved by
an AnimationPlayer track or a path become moving platforms, and enemies are kept only if some
script can hurt the player (die, damage, health, kill or a scene reload). With no goal
the coin farthest from the player is the goal and a note says so; `--goal NODE` or `--goal x,y`
picks another. Every decision is a note (`ledge import scene.tscn` prints them all; `check`
prints the ones that change the verdict).

**Physics.** The player script's constants are evaluated (constants, `@export` defaults, simple
arithmetic and `ProjectSettings.get_setting`): JUMP_VELOCITY (or JUMP_SPEED, JUMP_FORCE, or
jump_height with time_to_peak), SPEED (or WALK_SPEED, MAX_SPEED, speed), double jumps, coyote
time, jump buffering and jump cuts. The rise in pixels is not `v^2/2g`: it is summed tick by tick
the way `move_and_slide` integrates it (gravity added before the move, so the take-off tick moves
the full velocity). For Godot's template script (JUMP_VELOCITY -400, gravity 980, 60 ticks)
that gives 85.0 px, where `v^2/2g` gives 81.6 px. Ledge's `jump` is then `rise / cell height -
0.25` (its apex is `jump + 0.25` tiles) and `speed` is SPEED in cells per second.

Ledge's own platformer has a 6-frame jump buffer and cuts the jump when the button is released;
Godot's template has neither. The importer sets `jump_buffer: 1` and `variable_jump: no` unless
the script has a buffer or a release check (`is_action_just_released`, `jump_cut`, ...), so a
press counts only on its own frame and every jump rises the full height, as in Godot. Before this,
Ledge's winning inputs for the Sky Climb demo pressed jump a few frames early and missed in Godot.

**Measured against Godot 4.8.** `demo/godot/sky-climb` is a 30x14 scene built from Godot's
CharacterBody2D template. Method: Godot 4.8 headless (`--headless --fixed-fps 60`), a SceneTree
script that loads `player.tscn` on a floor, presses `ui_accept` for one physics tick and records
the lowest `position.y`: the player rose 85.068 px and ran 300.000 px/s. Ledge reports 85 px and
300 px/s. Then the solver's winning inputs for the fixed scene were fed to Godot 4.8 (a driver
node with `process_physics_priority = -1000` presses and releases `ui_right` and `ui_accept` each
physics tick): the player picked up all 4 coins and reached the flag on tick 151 of a 149-tick
Ledge run, on macOS headless and on Linux under Xvfb with `--rendering-driver opengl3`. The hero
video's last part is that Linux replay.

**Reports in Godot units.** Each diagnostic gets the node path, its Godot cell and pixel
position, the take-off position, the rise it needs, the rise the script gives, and the
JUMP_VELOCITY that would reach it (found by the same tick-by-tick sum):
`` `Flag` at Godot cell (26,3), (848,112) px jumping from (624,224) px; needs a jump rising
97.6 px; JUMP_VELOCITY -400 rises 85 px, JUMP_VELOCITY -430 would do it``. The JSON adds a
`godot` object with the same fields. Renders of a scene label the marks in pixels
(`NEEDS 98 PX, JUMP IS 85`).

**Writing back.** `level_edit` on a `.tscn` edits the converted level, then writes the change
into the scene: a changed cell becomes the atlas tile used most often with the same neighbours, a
moved or removed object moves or deletes its node, and every other byte of the file stays as it
was. `ledge export fixed.lvl --into scene.tscn` does the same for a level fixed elsewhere. Header
changes (a higher `jump`) are reported as the constant to change in the script, not written.

## Demo

`docs/hero.gif` and `docs/hero.mp4` (14 s) are made from one real Claude Code session
(`demo/hero/sky-climb/`: prompt, transcript and timings). `demo/hero/record.py` runs the
interactive `claude` TUI in a pseudo-terminal with `--strict-mcp-config`, no built-in tools, no
CLAUDE.md, no memory and only the ledge MCP server, types the prompt at 14 characters per second
and records an asciinema cast. The agent made 3 tool calls (`level_check`, `level_read`,
`level_edit`) and answered 8.9 s after the prompt was sent. `term.py` replays the cast with a
VT100 emulator and `compose_godot.py` cuts it: the first frame is Godot 4.8's own screenshot of
the scene with the verdict from `ledge check --json`, then the terminal (sped up as much as 11x; each
shot's source time range is in `hero.json`), then Godot 4.8 replaying the solver's inputs on the
fixed scene. Rows the TUI draws below the prompt box are cut from every frame.

**Side by side with Godot** (`demo/side-by-side/`, `docs/side-by-side.png`). Each run is
`claude -p` 2.1.357 with `--model claude-opus-5-5` in a new empty folder (or a copy of
`demo/godot/sky-climb` for the fix task), with `--setting-sources ""`, `--strict-mcp-config`,
`--disable-slash-commands`, `CLAUDE_CODE_DISABLE_CLAUDE_MDS=1` and
`CLAUDE_CODE_DISABLE_AUTO_MEMORY=1`, and a PATH with only the system directories and the engine.
Both sides get Bash, Read, Write, Edit, Glob and Grep. The Godot side has Godot 4.8 on PATH as
`godot` (a wrapper that always adds `--headless`) and no MCP server; the Ledge side has `ledge`
on PATH and `ledge mcp`. The run is thrown out if the init message lists any other tool, server,
skill or memory. Time is wall time of the `claude` process; cost and tool calls come from its
`result` message (`meta.json`). The prompts differ only in "Use Godot" or "Use ledge". Checks
afterwards: the Godot tower game was recorded under Xvfb with its own `--autoplay` bot (win,
25 of 25 coins, 0 deaths); the Ledge tower level was re-checked and replayed with `ledge check`
and `ledge play`; both fixed Sky Climb scenes were checked with `ledge check` and then played in
Godot 4.8 headless with Ledge's winning inputs (won on tick 151, 4 of 4 coins, on both).

`demo/agent-loop.sh` replays the older `.lvl` agent loop with the CLI and raw MCP messages, from
a real headless run (`demo/claude-run.txt`); `demo/make-video.sh` renders a 10 s video of it
with Playwright's paused clock (written to `docs/demo.mp4`, not kept in the repository).

## Known limits

- **Search size.** Each search stops at 12 million states (2.5 million in the browser), about 3 GB
  of memory at most on the levels measured. A search that stops there without a win gives
  `unknown`, never "not beatable". Many movers with unrelated periods make levels large for the
  search; `--max-states` raises the limit.
- **One blocker at a time.** Each explanation names the change that made the target reachable in
  a re-run. When several obstacles stand in a row, the first message can point at the nearest
  one only; fix it and check again.
- **Ledge's own physics.** "max is 3.0" is exact for Ledge's platformer. For a Godot scene the
  jump height, run speed, double jump, coyote time, jump buffer and jump cut come from the
  script, and the jump height matched Godot 4.8 to 0.1 px on the template script; acceleration,
  slopes, a double jump's own speed and floor snapping are not modelled (the report lists what
  was left out). Ledge moves the player at full speed at once, so a script with slow
  acceleration can make a jump look reachable that is not.
- **Godot goals are whole cells.** Ledge wins when the player box overlaps the goal's cell. A goal
  Area2D smaller than one tile can be missed in Godot by a pixel or two: the Sky Climb flag's
  trigger first was 24x40 px and the replay stopped 1 px short of it; a 32x48 trigger (one tile
  wide) wins. A goal guessed from the farthest coin is only a guess, and `--goal` fixes it.
- **Binary size.** The CLI is 1.22 MB on macOS arm64 with the browser build and the Godot
  importer inside; about 160 KB of a Linux build is the standard library's backtrace printer,
  which only a nightly `-Zbuild-std` build removes.
- **Browser.** The renderer draws the whole level every frame and the page copies only the
  visible window, so very large levels cost more per frame than they show. A check that hits the
  search cap takes as long in the worker as in the CLI (longer in wasm), but the page stays
  playable meanwhile.
- **Gameplay.** Enemies only walk or patrol (no jumping, chasing or stomping). The importer does
  not read per-tile collision shapes or object rotation in LDtk and Tiled maps, and detects
  top-down mode only in Godot scenes (a player script with no gravity or jump).
- **MCP** is stdio only; there is no HTTP transport.
