# Changelog

## 0.1.0 - 2026-12-22

First release.

- Plain-text level format for platformer and top-down levels: solid blocks, one-way platforms,
  ladders, spikes, coins, keys and doors, enemies and moving platforms.
- Deterministic integer physics at 60 steps per second.
- `ledge check`: plays every route headless and reports unreachable goals, coins and keys with
  the jump or gap they need, softlocks, skipped coins, and spikes, enemies, low ceilings or
  locked doors on the only path. Text for people, `--json` for agents.
- `ledge solve`, `ledge play`, `ledge render` (PNG and GIF), `ledge new`, `ledge import` (LDtk
  and Tiled), `ledge bench`.
- `ledge mcp`: MCP server on stdio with ten tools.
- Browser build: `ledge play --web` writes one HTML file you can play with the keyboard.
