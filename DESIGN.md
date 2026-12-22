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

Searches stop at the level time limit or 2.5 million nodes; a capped search is reported.
On an M4 Max the 20 test and demo levels check in 2-731 ms (median 26 ms, on a loaded
machine); a random 160x40 level takes 2.8 s and a 400x60 one 2.5 s with about 780 MB peak
memory.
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
- **Walled off**: if nothing helps, the nearest reachable tile to the target is reported.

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
same frame as in the CLI. `render()` returns RGBA that is drawn at the level's own size and
scaled by CSS with `image-rendering: pixelated`. `check()` runs after the first frame and fills
the diagnostics panel; hovering a diagnostic marks its tile and its take-off tile.

`ledge play --web` writes one self-contained HTML file: it fills three empty script tags in
`web/index.html` (`ledge-wasm` with the base64 of the raw-deflated module and
`data-deflate="raw"`, `ledge-level` with the base64 level text, `ledge-inputs` with an input
string) and inlines `app.js`. The page inflates the module with `DecompressionStream`. The CLI's
`build.rs` deflates `web/ledge.wasm` at build time, which keeps the CLI under 1 MB on macOS.

## CLI and MCP server (`ledge`)

The CLI is a thin layer over the core: `check`, `solve`, `render`, `play`, `new`, `import`,
`mcp`, `bench`, `legend`. Exit codes: 0 beatable with no errors, 1 problems found, 2 unusable
input.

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
the first level is the broken demo level, so the page opens on its diagnostic.

## Demo

`demo/agent-loop.sh` replays the agent loop with the CLI and raw MCP messages. The edit it
applies is the one Claude Code made in a real headless run with only the ledge MCP server
(`demo/claude-run.txt`). `demo/make-video.sh` renders the 10 s video: a terminal scene and the
single-file browser page are captured frame by frame in headless Chromium with Playwright's
paused clock (so playback speed is exact), then encoded with ffmpeg to `docs/demo.mp4` and
`docs/demo.gif`.

## Known limits

- **Search size.** Each search stops at 2.5 million states. Test levels are at most 30x13 tiles;
  a random 160x40 level checks in 2.8 s and a 400x60 level in 2.5 s with about 780 MB of memory.
  Larger levels, or many movers with unrelated periods, can hit the cap. The report then says
  `search_capped`, and "not beatable" from a capped search is not proof.
- **One blocker at a time.** Each explanation names the change that made the target reachable in
  a re-run. When several obstacles stand in a row, the first message can point at the nearest
  one only; fix it and check again.
- **Ledge's own physics.** "max is 3.0" is exact for Ledge's platformer, not for another
  engine's.
- **Binary size.** The Linux x86_64 build is 1.10 MB; about 160 KB of it is the standard
  library's backtrace printer, which only a nightly `-Zbuild-std` build removes.
- **Browser.** `check` runs on the main thread, so the page pauses for 0.2-0.4 s on levels with
  movers. There is no camera: the whole level is drawn at once.
- **Gameplay.** Enemies only walk or patrol (no jumping, chasing or stomping). The importer does
  not read per-tile collision shapes, object rotation or speeds, and does not detect top-down
  maps by itself.
- **MCP** is stdio only; there is no HTTP transport.
