# Architecture

How the code is put together today. Why it is built this way is recorded in [adr/0003-project-structure.md](adr/0003-project-structure.md); what the game should be is in [gdd/](gdd/). This document describes the current state and changes with the code.

## Crates
- `simulation`: the game rules and the data they work on. No Bevy, except derives behind the optional `bevy` feature.
- `client`: everything Bevy: rendering, input, UI, the map editor, and reading the data files.
- `persistence`: saving and loading maps, and migrating older formats.
- `apps/game`: the executable. It only builds the client app and runs it.

## Simulation
The rules are plain structs and functions, tested without a Bevy app.

- `run.rs`: `Run` is one expedition. It holds the seed and its random number generator, the squad, the current unit offer, the battles started so far, and the stage (`RunStage`: starting squad, ready for battle, in battle, reward).
- `battle.rs` and `battle/`: `Battle` is one battle.
  - It has a phase (`BattlePhase`: placement, turns, ended) and the placed units with their teams. 
  - It works on copies of the squad. That is why health and status effects reset between battles, and why levels have to be written back to the `Run` explicitly.
  - `timeline.rs`: the charge time turn order and the active turn with its action points and movement budget.
  - `movement.rs`: movement costs and limits.
  - `skill_use.rs`: targeting, damage and skill use.
  - `status_effects.rs`: status effects, and `BattleUnit::stats()`.
  - `ai.rs`: the enemy AI.
- `encounter.rs`: the threat budget and the encounter templates that generate enemies.
- `level.rs`: experience, level-ups and stat growth.
- `unit_generation.rs`: random units for the offers.
- `pathfinding.rs`: paths and reachable tiles on a `GameMap`, with heights, fluids and occupied tiles.
- `random.rs`: the `Random` trait and `SeededRandom`. All randomness goes through the run's generator, so a seed always gives the same run.
- `definitions.rs` and `id.rs`: `Definitions<T>` and `Id<T>` for the data loaded from the files.

### Conventions
- Most actions have a `plan_*` method that works out the result without changing anything (`plan_move`, `plan_skill`), and a method that applies it. Previews and the AI use the plan, so they see exactly what would happen.
- Failures are error enums, not `Option`s. A failed action changes nothing.
- In battle, read stats through `BattleUnit::stats()`, never `unit.stats`. Status effects only show up there.
- Anything that can kill a unit must call `Battle::check_outcome()` afterwards.
- `Definitions` is a `HashMap`, whose order changes with every program run. Sort the ids before drawing from them at random, or the same seed gives different results.

## Client
- `AppState` (`lib.rs`): main menu, map editor, squad selection, battle.
- `MapState` (`map.rs`): whether a map is loaded. `LoadMapCommand` and `UnloadMapCommand` load and unload maps; tiles are spawned in `map/map_spawning.rs`.
- `data/`: reads the files in `assets/data/` with leafwing_manifest. Each manifest splits into definitions for the simulation and visuals for the client.
- `squad_selection/`: the squad selection and reward screen.
- `battle/`: everything on the battle screen.
- `map/map_highlighting/`: tile highlights. A system inserts a highlight resource, such as `RangeHighlights`, and the plugin turns it into highlight entities. `PathLine` is the exception: it is shown as one generated line mesh (`path_line.rs`), whose geometry is a pure function tested without rendering.
- `tile_material.rs` and `sprite_material.rs`: the custom materials for tile outlines and sprite outlines. Their shaders are in `assets/shaders/`.
- `sprite_picking.rs`: a picking backend for `SpritePickable` meshes that only hits the texels the sprite material draws, so the transparent parts of a sprite don't block the tiles behind it. The mesh picking backend would hit the whole quad.

### Commands and results
Every change to the run or the battle comes in as a command message and goes out as a result message: `MoveUnitCommand` is answered by `UnitMoved`, `UseSkillCommand` by `SkillUsed`, and so on. Command listeners call the simulation; presentation reacts to the result messages. The AI sends the same commands as the player.

- Presentation never reacts to the `Battle` resource changing, only to result messages. Each result names the units it concerns, so only those are updated. `BattleStarted` reports the start, with the enemies already placed.
- Status effects that change have their own messages, written right after the action's result: one `StatusEffectEnded` for every status effect an action ended, then one `StatusEffectApplied` for every one it applied. The simulation reports them in `UnitMove`, `SkillUse` and `TurnEnd` (`ended_status_effects`), and a plan predicts them too.
- Shared run conditions and readers in `battle.rs`: `turns_may_have_changed()` for whose turn it is and the turn order, `UnitsChanged` for a unit's health or status effects, including their charges and turns left.

### Battle system order
Battle systems run in `BattleSystems`, in this order:
1. `Input`: clicks and the AI turn into commands.
2. `Commands`: commands change the `Battle` and write results.
3. `UnitEntities`: unit entities are spawned, moved and despawned as the results report.
4. `Selection`: units are hovered and selected.

Tile picking (`TilePickingSystems`) runs before all of them. `in_battle_phase(...)` and `no_unit_is_moving` are the usual run conditions.

### Selection and actions
- `UnitEntity` marks the entity showing a unit. It is immutable, and its hooks keep the `UnitEntities` index up to date, which finds a unit's entity by its `BattleUnitId`.
- `Hovered`, `Selected` and `Targeted` mark unit entities, and decide the sprite outline.
- `SelectedUnitAction` (`battle/unit_actions.rs`) is the state of the active unit: none, move, or attacking with a skill.
- `TilePickingProxy` lets any entity count as a tile for picking, such as unit sprites, which are picked through `SpritePickable`. `UnitProxy` does the same for UI that stands for a unit, such as the turn order bar.

## Tests
- Simulation tests live next to the code. Battle test helpers are in the tests module of `battle.rs`.
- Client tests build small Bevy apps without rendering. The helpers in `battle/test_support.rs` set up the data, a battle and common flows, such as `win_and_continue`.
- Tests are named after the behaviour they check.

## Bevy pitfalls we ran into
- Changing an image at runtime doesn't reach materials that already use it, until those materials are touched with `get_mut`.
- When the pointer hits nothing, the click lands on the `Window` entity.
- Sprite images get a one-texel transparent margin when they load, so the outline fits. This assumes no asset hot reload.
