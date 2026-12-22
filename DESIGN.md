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
Typical numbers on an M-series Mac: static levels 3-75 ms, levels with movers 0.3-0.8 s.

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

- `crates/ledge-core/tests/golden.rs`: every `tests/levels/*.lvl` is checked and compared with
  its `.expect` file (`LEDGE_BLESS=1` rewrites them); each beatable level's solution is replayed
  in the real physics and must win with the reported coins; the file name sets the expected
  verdict and diagnostic code.
- `crates/ledge-core/tests/props.rs`: proptest generates random bordered levels in both modes;
  any solution must replay to a win with the same frames and coins, the trace must survive
  encode/decode, check must be deterministic, and the player must never end a frame inside a
  wall.
