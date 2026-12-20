mod placement_ui;
mod unit_sprites;

use crate::AppState;
use crate::battle::placement_ui::PlacementUiPlugin;
use crate::battle::unit_sprites::UnitSpritesPlugin;
use crate::data::MonsterManifest;
use crate::map::{LoadMapCommand, MapState, UnloadMapCommand};
use bevy::prelude::*;
use simulation::{Battle, BattleUnitId, GameMap, Hex, Run};
use std::path::PathBuf;

/// A battle, from loading its map to placing the squad.
///
/// 1. [StartBattleCommand] opens [AppState::Battle] and loads the battle map
/// 2. Once the map is ready, the [Battle] starts with the enemies placed, or the game returns to the main menu
/// 3. [PlaceUnitCommand] places a squad unit, answered by [UnitPlaced]
/// 4. [RemoveUnitCommand] takes a placed squad unit off the map again, answered by [UnitRemoved]
pub struct BattlePlugin;
impl Plugin for BattlePlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins(BattleCommandsPlugin);
        app.add_plugins(UnitSpritesPlugin);
        app.add_plugins(PlacementUiPlugin);
    }
}

/// Handles the commands of a battle, without showing anything.
struct BattleCommandsPlugin;
impl Plugin for BattleCommandsPlugin {
    fn build(&self, app: &mut App) {
        app.add_message::<StartBattleCommand>();
        app.add_message::<PlaceUnitCommand>();
        app.add_message::<UnitPlaced>();
        app.add_message::<RemoveUnitCommand>();
        app.add_message::<UnitRemoved>();

        app.add_systems(
            Update,
            (
                start_battle_command_listener
                    .run_if(on_message::<StartBattleCommand>)
                    .run_if(in_state(AppState::SquadSelection)),
                (
                    place_unit_command_listener.run_if(on_message::<PlaceUnitCommand>),
                    remove_unit_command_listener.run_if(on_message::<RemoveUnitCommand>),
                )
                    .run_if(resource_exists::<Battle>)
                    .run_if(in_state(AppState::Battle)),
            )
                .in_set(BattleSystems::Commands),
        );
        app.add_systems(
            OnEnter(MapState::Ready),
            start_battle.run_if(in_state(AppState::Battle)),
        );
        app.add_systems(OnExit(AppState::Battle), clean_up);
    }
}

/// System sets of the battle, so its presentation can be updated after commands were handled.
#[derive(SystemSet, Debug, Clone, PartialEq, Eq, Hash)]
enum BattleSystems {
    Commands,
}

/// The map every battle is fought on, for now.
const TEST_MAP: [&str; 3] = ["assets", "maps", "test.map.ron"];

/// Send this [Message] to start a battle with the [Run]'s squad, once the squad is full.
#[derive(Message, Clone, Copy)]
pub struct StartBattleCommand;

/// Send this [Message] to place the squad unit `unit` on the tile at `hex`.
#[derive(Message, Clone, Copy)]
pub struct PlaceUnitCommand {
    pub unit: BattleUnitId,
    pub hex: Hex,
}

/// Sent after a [PlaceUnitCommand] placed a unit.
#[derive(Message, Clone, Copy)]
pub struct UnitPlaced {
    pub unit: BattleUnitId,
    #[expect(dead_code, reason = "part of the result, nothing needs it yet")]
    pub hex: Hex,
}

/// Send this [Message] to take the placed squad unit `unit` off the map.
#[derive(Message, Clone, Copy)]
pub struct RemoveUnitCommand {
    pub unit: BattleUnitId,
}

/// Sent after a [RemoveUnitCommand] took a unit off the tile at `hex`.
#[derive(Message, Clone, Copy)]
#[expect(dead_code, reason = "part of the result, nothing needs it yet")]
pub struct UnitRemoved {
    pub unit: BattleUnitId,
    pub hex: Hex,
}

fn start_battle_command_listener(
    mut messages: MessageReader<StartBattleCommand>,
    run: Res<Run>,
    mut next_state: ResMut<NextState<AppState>>,
    mut load_map: MessageWriter<LoadMapCommand>,
) {
    // Several commands in one frame still start one battle.
    messages.clear();

    if !run.is_squad_full() {
        warn!("Could not start a battle: the squad is not full yet");
        return;
    }

    let path: PathBuf = match std::env::current_dir() {
        Ok(dir) => TEST_MAP.iter().fold(dir, |path, part| path.join(part)),
        Err(error) => {
            error!("Could not find the battle map: {error}");
            return;
        }
    };

    next_state.set(AppState::Battle);
    load_map.write(LoadMapCommand::Path { path });
}

/// Starts the [Battle] on the freshly loaded map, or returns to the main menu if the map is not set up for it.
fn start_battle(
    mut commands: Commands,
    map: Res<GameMap>,
    mut run: ResMut<Run>,
    monsters: Res<MonsterManifest>,
    mut unload_map: MessageWriter<UnloadMapCommand>,
) {
    let squad = run.squad().to_vec();
    match Battle::start(&map, &squad, &monsters.definitions, run.random_mut()) {
        Ok(battle) => {
            commands.insert_resource(battle);
        }
        Err(error) => {
            error!("Could not start the battle: {error}");
            unload_map.write(UnloadMapCommand::UnloadAndReturnToMainMenu);
        }
    }
}

fn place_unit_command_listener(
    mut messages: MessageReader<PlaceUnitCommand>,
    mut battle: ResMut<Battle>,
    mut placed: MessageWriter<UnitPlaced>,
) {
    for command in messages.read() {
        match battle.place(command.unit, command.hex) {
            Ok(()) => {
                placed.write(UnitPlaced {
                    unit: command.unit,
                    hex: command.hex,
                });
            }
            Err(error) => warn!(
                "Could not place unit {:?} on {:?}: {error}",
                command.unit, command.hex
            ),
        }
    }
}

fn remove_unit_command_listener(
    mut messages: MessageReader<RemoveUnitCommand>,
    mut battle: ResMut<Battle>,
    mut removed: MessageWriter<UnitRemoved>,
) {
    for command in messages.read() {
        match battle.remove(command.unit) {
            Ok(hex) => {
                removed.write(UnitRemoved {
                    unit: command.unit,
                    hex,
                });
            }
            Err(error) => warn!("Could not remove unit {:?}: {error}", command.unit),
        }
    }
}

fn clean_up(mut commands: Commands) {
    commands.remove_resource::<Battle>();
}

#[cfg(test)]
mod tests {
    use super::{
        BattleCommandsPlugin, PlaceUnitCommand, RemoveUnitCommand, StartBattleCommand, TEST_MAP,
        UnitPlaced, UnitRemoved,
    };
    use crate::AppState;
    use crate::data::MonsterManifest;
    use crate::map::{LoadMapCommand, MapState, UnloadMapCommand};
    use bevy::ecs::message::Messages;
    use bevy::prelude::*;
    use bevy::state::app::StatesPlugin;
    use simulation::{
        BaseStats, Battle, BattleUnitId, Definitions, ENEMY_MONSTER, GameMap, Hex, HexagonalMap,
        Id, Monster, Run, STARTING_SQUAD_SIZE, SpawnSide, SpawnTiles, TileData, UnitClass,
        UnitDefinitions, UnitRace, Weapon,
    };
    use std::path::PathBuf;

    fn stats() -> BaseStats {
        BaseStats {
            health: 1,
            mana: 1,
            movement: 1,
            jump: 1,
            strength: 1,
            speed: 1,
        }
    }

    fn monsters() -> Definitions<Monster> {
        Definitions::from_iter([(
            ENEMY_MONSTER,
            Monster {
                name: "Slime".to_string(),
                description: String::new(),
                base_stats: stats(),
                base_attack: 1,
                skills: Vec::new(),
            },
        )])
    }

    /// A run whose squad holds `size` units.
    fn run(size: usize) -> Run {
        let classes = Definitions::from_iter([(
            Id::from_name("Knight"),
            UnitClass {
                name: "Knight".to_string(),
                description: String::new(),
                base_stats: stats(),
                starting_weapon: Id::from_name("Sword"),
                starting_skills: Vec::new(),
            },
        )]);
        let races = Definitions::from_iter([(
            Id::from_name("hooman"),
            UnitRace {
                name: "hooman".to_string(),
                description: String::new(),
                base_stats: stats(),
                names: vec!["Alex".to_string()],
            },
        )]);
        let weapons = Definitions::from_iter([(
            Id::from_name("Sword"),
            Weapon {
                name: "Sword".to_string(),
                description: String::new(),
                base_stats: stats(),
                base_attack: 1,
                basic_attack: Id::from_name("Melee Attack"),
            },
        )]);
        let definitions = UnitDefinitions {
            classes: &classes,
            races: &races,
            weapons: &weapons,
        };

        let mut run = Run::start(1, definitions).unwrap();
        for _ in 0..size {
            run.pick(0, definitions).unwrap();
        }
        run
    }

    fn map(spawn_positions: Vec<SpawnTiles>) -> GameMap {
        GameMap {
            radius: 3,
            tiles: HexagonalMap::new(Hex::ZERO, 3, |_| TileData {
                height: 1,
                surface: Id::from_name("Grass"),
                fluid: None,
            }),
            spawn_positions,
        }
    }

    fn roomy_spawn_tiles() -> SpawnTiles {
        let row = |y| (-3..=0).map(|x| Hex::new(x, y)).collect();
        SpawnTiles::new(row(2), row(-1)).unwrap()
    }

    /// An app running only the battle rules, without the screen, in the squad selection.
    fn app(squad_size: usize) -> App {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, StatesPlugin));
        app.insert_state(AppState::SquadSelection);
        app.init_state::<MapState>();
        app.add_message::<LoadMapCommand>();
        app.add_message::<UnloadMapCommand>();
        app.insert_resource(run(squad_size));
        app.insert_resource(MonsterManifest {
            definitions: monsters(),
            visuals: Default::default(),
        });
        app.add_plugins(BattleCommandsPlugin);
        app
    }

    /// What the map plugin does after a [LoadMapCommand]: the map is inserted and becomes ready.
    fn load_map(app: &mut App, map: GameMap) {
        app.insert_resource(map);
        app.world_mut()
            .resource_mut::<NextState<MapState>>()
            .set(MapState::Ready);
        app.update();
    }

    /// An app in a started battle on a map with plenty of spawn positions.
    fn battle_app() -> App {
        let mut app = app(STARTING_SQUAD_SIZE);
        app.world_mut().write_message(StartBattleCommand);
        app.update();
        load_map(&mut app, map(vec![roomy_spawn_tiles()]));
        app
    }

    fn first_squad_unit(app: &App) -> BattleUnitId {
        let battle = app.world().resource::<Battle>();
        battle.unplaced_squad_units().next().unwrap().0
    }

    #[test]
    fn start_battle_command_opens_battle_and_loads_map() {
        let mut app = app(STARTING_SQUAD_SIZE);

        app.world_mut().write_message(StartBattleCommand);
        app.update();
        app.update();

        assert_eq!(
            AppState::Battle,
            *app.world().resource::<State<AppState>>().get()
        );
        assert!(
            !app.world()
                .resource::<Messages<LoadMapCommand>>()
                .is_empty()
        );
    }

    #[test]
    fn start_battle_command_with_incomplete_squad_changes_nothing() {
        let mut app = app(STARTING_SQUAD_SIZE - 1);

        app.world_mut().write_message(StartBattleCommand);
        app.update();
        app.update();

        assert_eq!(
            AppState::SquadSelection,
            *app.world().resource::<State<AppState>>().get()
        );
    }

    #[test]
    fn ready_map_starts_battle_with_the_squad() {
        let app = battle_app();

        let battle = app.world().resource::<Battle>();
        assert_eq!(STARTING_SQUAD_SIZE, battle.unplaced_squad_units().count());
        assert!(
            battle
                .placed_units()
                .all(|(id, _)| battle.unit(id).unwrap().side == SpawnSide::Enemy)
        );
    }

    #[test]
    fn map_without_spawn_positions_returns_to_main_menu() {
        let mut app = app(STARTING_SQUAD_SIZE);
        app.world_mut().write_message(StartBattleCommand);
        app.update();

        load_map(&mut app, map(Vec::new()));

        assert!(app.world().get_resource::<Battle>().is_none());
        let unloads = app.world().resource::<Messages<UnloadMapCommand>>();
        assert!(matches!(
            unloads.iter_current_update_messages().next(),
            Some(UnloadMapCommand::UnloadAndReturnToMainMenu)
        ));
    }

    #[test]
    fn place_unit_command_places_unit_and_reports_it() {
        let mut app = battle_app();
        let unit = first_squad_unit(&app);

        app.world_mut().write_message(PlaceUnitCommand {
            unit,
            hex: Hex::new(0, 2),
        });
        app.update();

        let battle = app.world().resource::<Battle>();
        assert_eq!(Some(Hex::new(0, 2)), battle.position(unit));
        assert!(!app.world().resource::<Messages<UnitPlaced>>().is_empty());
    }

    #[test]
    fn place_unit_command_on_enemy_spawn_position_changes_nothing() {
        let mut app = battle_app();
        let unit = first_squad_unit(&app);

        app.world_mut().write_message(PlaceUnitCommand {
            unit,
            hex: Hex::new(0, -1),
        });
        app.update();

        assert_eq!(None, app.world().resource::<Battle>().position(unit));
        assert!(app.world().resource::<Messages<UnitPlaced>>().is_empty());
    }

    #[test]
    fn remove_unit_command_removes_placed_unit_and_reports_it() {
        let mut app = battle_app();
        let unit = first_squad_unit(&app);
        app.world_mut().write_message(PlaceUnitCommand {
            unit,
            hex: Hex::new(0, 2),
        });
        app.update();

        app.world_mut().write_message(RemoveUnitCommand { unit });
        app.update();

        assert_eq!(None, app.world().resource::<Battle>().position(unit));
        assert!(!app.world().resource::<Messages<UnitRemoved>>().is_empty());
    }

    #[test]
    fn leaving_the_battle_ends_it() {
        let mut app = battle_app();

        app.world_mut()
            .resource_mut::<NextState<AppState>>()
            .set(AppState::MainMenu);
        app.update();

        assert!(app.world().get_resource::<Battle>().is_none());
    }

    #[test]
    fn test_map_can_hold_a_full_squad_and_the_most_enemies() {
        let path = TEST_MAP.iter().fold(
            PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../.."),
            |path, part| path.join(part),
        );
        let map = persistence::read_map(&path).unwrap();

        assert!(!map.spawn_positions.is_empty());
        for tiles in &map.spawn_positions {
            assert!(tiles.player().len() >= STARTING_SQUAD_SIZE);
            assert!(tiles.enemy().len() >= simulation::MAX_ENEMIES as usize);
        }
    }
}
