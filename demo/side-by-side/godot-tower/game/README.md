# Ruined Tower

A small Godot 4 platformer. A little explorer climbs a ruined tower, collects coins,
finds the key that opens a locked door, rides a moving platform over a spike pit,
and reaches the flag at the top. All art is drawn in code, so there are no asset files.

## Play

Open the folder in Godot 4.8 (or later) and press F5, or run:

    godot --path .

| Action  | Keys                         | Gamepad        |
|---------|------------------------------|----------------|
| Move    | A / D or Left / Right        | D-pad / stick  |
| Jump    | Space, W, Up or Z (hold for a higher jump) | A |
| Restart | R                            | Start          |

## The climb

1. **Ground floor**: climb the broken ledges in a zig-zag up to the key room.
2. **Key room**: a locked door blocks the way left. The key sits on the ledge above.
   Walk into the door while holding the key to open it.
3. **Shaft**: jump up through the stacked ledges to the edge of the spike pit.
4. **Spike pit**: wait for the glowing slab to stop next to you, step on, and ride it
   across. Touching the spikes sends you back to the last checkpoint (the blue braziers).
5. **Upper tower**: climb to the summit and touch the flag.

## Automated playthrough (proof it can be finished)

`scripts/bot.gd` plays the level from start to finish. It uses the same input
actions a person uses and never teleports the player. It also checks that the
door stays shut without the key, that the platform carries the player, that all
25 coins can be reached, and that the game is won.

    godot --headless --path . -- --autoplay           # exit code 0 = finished
    godot --headless --path . -- --autoplay-hazard    # also dies in the spikes once to test respawn
    godot --path . -- --autoplay                      # watch it play

## Files

- `scripts/main.gd`: level layout (in tile units), game rules, checkpoints, win
- `scripts/player.gd`: movement (coyote time, jump buffer, variable jump height) and the explorer drawing
- `scripts/moving_platform.gd`, `door.gd`, `pickup.gd` (coins and key), `spikes.gd`, `flag.gd`, `checkpoint.gd`
- `scripts/level_art.gd`, `background.gd`, `hud.gd`: visuals and UI
- `scripts/bot.gd`: autoplay verifier
