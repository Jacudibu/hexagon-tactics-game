//! Helpers for tests of the battle: an app running the battle rules on a small map.

use crate::AppState;
use crate::battle::BattleCommandsPlugin;
use crate::battle::unit_actions::{AttackMode, SelectedUnitAction};
use crate::battle::{PlaceUnitCommand, StartBattleCommand, StartTurnsCommand};
use crate::data::{MonsterManifest, SkillManifest};
use crate::map::{LoadMapCommand, MapState, UnloadMapCommand};
use bevy::prelude::*;
use bevy::state::app::StatesPlugin;
use simulation::{
    BaseStats, Battle, BattleUnitId, Definitions, ENEMY_MONSTER, GameMap, Hex, HexagonalMap, Id,
    Monster, Run, STARTING_SQUAD_SIZE, Skill, SpawnSide, SpawnTiles, TargetShape, TeamId,
    TeamOwner, TileData, UnitClass, UnitDefinitions, UnitRace, Weapon,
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

/// The skill every squad unit knows, through its sword.
pub(super) const MELEE_ATTACK: Id<Skill> = Id::from_name("Melee Attack");

/// The skill every squad unit knows through its class, hitting everyone in a circle.
pub(super) const FIREBALL: Id<Skill> = Id::from_name("Fireball");

/// [MELEE_ATTACK], for 2 AP, on enemies, reaching across the whole map of [map] so tests need not
/// move the units first, and [FIREBALL], for 2 AP, hitting everyone in a circle of radius 1 around any tile
/// within the same range.
fn skills() -> Definitions<Skill> {
    Definitions::from_iter([
        (
            MELEE_ATTACK,
            Skill {
                name: "Melee Attack".to_string(),
                description: String::new(),
                ap_cost: 2,
                min_range: 1,
                max_range: 6,
                can_target_enemies: true,
                can_target_allies: false,
                can_target_self: false,
                target_shape: TargetShape::Tile,
                damage_percent: 100,
            },
        ),
        (
            FIREBALL,
            Skill {
                name: "Fireball".to_string(),
                description: String::new(),
                ap_cost: 2,
                min_range: 1,
                max_range: 6,
                can_target_enemies: true,
                can_target_allies: true,
                can_target_self: true,
                target_shape: TargetShape::Circle {
                    radius: 1,
                    falloff_percent: 33,
                },
                damage_percent: 100,
            },
        ),
    ])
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
            starting_skills: vec![FIREBALL],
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
            basic_attack: MELEE_ATTACK,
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
    app.add_sub_state::<SelectedUnitAction>();
    app.add_computed_state::<AttackMode>();
    app.init_state::<MapState>();
    app.add_message::<LoadMapCommand>();
    app.add_message::<UnloadMapCommand>();
    app.insert_resource(run(squad_size));
    app.insert_resource(MonsterManifest {
        definitions: monsters(),
        visuals: Default::default(),
    });
    app.insert_resource(SkillManifest {
        definitions: skills(),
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
        .filter(|(unit, _)| battle.unit(*unit).unwrap().team == TeamId::Enemy)
        .map(|(_, hex)| hex)
        .collect()
}

/// Places every squad unit on a free player spawn position.
pub(super) fn place_squad(app: &mut App) {
    let battle = app.world().resource::<Battle>();
    let placements: Vec<(BattleUnitId, Hex)> = battle
        .unplaced_squad_units()
        .map(|(unit, _)| unit)
        .zip(battle.free_spawn_positions(SpawnSide::Player))
        .collect();
    for (unit, hex) in placements {
        app.world_mut()
            .write_message(PlaceUnitCommand { unit, hex });
    }
    app.update();
    assert_eq!(
        0,
        app.world()
            .resource::<Battle>()
            .unplaced_squad_units()
            .count()
    );
}

/// An app in a battle whose squad is placed and whose turns have started.
///
/// The squad units are faster than the enemies, so a squad unit has the first turn.
pub(super) fn turns_app() -> App {
    let mut app = battle_app();
    place_squad(&mut app);
    app.world_mut().write_message(StartTurnsCommand);
    app.update();
    app
}

/// Who controls the active unit, if any unit is active.
pub(super) fn active_unit_owner(app: &App) -> Option<TeamOwner> {
    let battle = app.world().resource::<Battle>();
    let turn = battle.active_turn()?;
    battle.unit(turn.unit).map(|unit| unit.team.owner())
}
