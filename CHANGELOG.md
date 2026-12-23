# Changelog

## 0.1.0 - 2026-12-23

First release.

- Godot 4 scenes (`.tscn`) work in every command and MCP tool: TileMapLayer and TileMap tiles
  with their TileSet collision, instanced scenes, the player script's JUMP_VELOCITY, SPEED,
  double jump, coyote time, jump buffer and jump cut, and the project gravity. Reports name the
  node, its Godot cell and pixels, the rise it needs and the JUMP_VELOCITY that would reach it.
  `level_edit` and `ledge export` write a fixed level back into the scene.
- Plain-text level format for platformer and top-down levels: solid blocks, one-way platforms,
  ladders, spikes, coins, keys and doors, enemies and moving platforms.
- Deterministic integer physics at 60 steps per second.
- `ledge check`: searches the real physics headless and reports unreachable goals, coins and
  keys with the jump or gap they need, softlocks, skipped coins, and spikes, enemies, low
  ceilings or locked doors on the only path. When the search hits its limit the verdict is
  `unknown` (exit code 3), never a guessed cause; `--max-states` raises the limit. Text for
  people, `--json` for agents.
- `ledge solve`, `ledge play`, `ledge render` (PNG and GIF, with a following camera), `ledge new`,
  `ledge import` (Godot, LDtk and Tiled), `ledge export`, `ledge bench`. Unknown flags are
  rejected with a suggestion.
- `ledge mcp`: MCP server on stdio with ten tools.
- Browser build: `ledge play --web` writes one HTML file you can play with the keyboard or the
  on-screen pad on a phone; the check runs in a worker.
