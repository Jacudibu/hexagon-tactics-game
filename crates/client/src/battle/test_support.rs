//! Helpers for tests of the battle: an app running the battle rules on a small map.

use crate::AppState;
use crate::battle::BattleCommandsPlugin;
use crate::battle::StartBattleCommand;
use crate::data::MonsterManifest;
use crate::map::{LoadMapCommand, MapState, UnloadMapCommand};
use bevy::prelude::*;
use bevy::state::app::StatesPlugin;
use simulation::{
    BaseStats, Battle, BattleUnitId, Definitions, ENEMY_MONSTER, GameMap, Hex, HexagonalMap, Id,
    Monster, Run, STARTING_SQUAD_SIZE, SpawnSide, SpawnTiles, TileData, UnitClass, UnitDefinitions,
    UnitRace, Weapon,
};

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

pub(super) fn map(spawn_positions: Vec<SpawnTiles>) -> GameMap {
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
pub(super) fn app(squad_size: usize) -> App {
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
pub(super) fn load_map(app: &mut App, map: GameMap) {
    app.insert_resource(map);
    app.world_mut()
        .resource_mut::<NextState<MapState>>()
        .set(MapState::Ready);
    app.update();
}

/// An app in a started battle on a map with plenty of spawn positions.
pub(super) fn battle_app() -> App {
    let mut app = app(STARTING_SQUAD_SIZE);
    app.world_mut().write_message(StartBattleCommand);
    app.update();
    load_map(&mut app, map(vec![roomy_spawn_tiles()]));
    app
}

pub(super) fn first_squad_unit(app: &App) -> BattleUnitId {
    let battle = app.world().resource::<Battle>();
    battle.unplaced_squad_units().next().unwrap().0
}

/// Where the enemies of the battle stand.
pub(super) fn enemy_positions(app: &App) -> Vec<Hex> {
    let battle = app.world().resource::<Battle>();
    battle
        .placed_units()
        .filter(|(unit, _)| battle.unit(*unit).unwrap().side == SpawnSide::Enemy)
        .map(|(_, hex)| hex)
        .collect()
}
