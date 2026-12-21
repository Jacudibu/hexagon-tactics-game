//! Helpers for tests of the battle: an app running the battle rules on a small map.

use crate::AppState;
use crate::battle::BattleCommandsPlugin;
use crate::battle::unit_actions::{AttackMode, SelectedUnitAction};
use crate::battle::unit_sprites::UnitEntities;
use crate::battle::{
    ContinueRunCommand, EndTurnCommand, PlaceUnitCommand, StartBattleCommand, StartTurnsCommand,
    UseSkillCommand,
};
use crate::data::{
    EncounterManifest, MonsterManifest, SkillManifest, StatusEffectManifest, UnitClassManifest,
    UnitRaceManifest, WeaponManifest,
};
use crate::map::{LoadMapCommand, MapState, UnloadMapCommand};
use bevy::prelude::*;
use bevy::state::app::StatesPlugin;
use bevy::time::TimeUpdateStrategy;
use simulation::{
    BaseStats, Battle, BattleOutcome, BattleUnitId, Condition, Definitions, Encounter,
    EncounterEnemy, GameMap, Hex, HexagonalMap, Id, Modifiers, Monster, Run, STARTING_SQUAD_SIZE,
    Skill, SkillEffect, SpawnSide, SpawnTiles, StatGrowth, StatusEffect, TargetShape, TeamId,
    TeamOwner, Threat, TileData, UnitClass, UnitDefinitions, UnitRace, Weapon,
};
use std::time::Duration;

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

/// The only monster of the tests.
pub(crate) const SLIME: Id<Monster> = Id::from_name("Slime");

/// The slime, knowing `skills`. It costs 3 threat, plus 2 per level, and does not grow.
fn monsters(skills: Vec<Id<Skill>>) -> Definitions<Monster> {
    Definitions::from_iter([(
        SLIME,
        Monster {
            name: "Slime".to_string(),
            description: String::new(),
            base_stats: stats(),
            growth: StatGrowth::default(),
            threat: Threat {
                base: 3,
                per_level: 2,
            },
            base_attack: 1,
            skills,
        },
    )])
}

/// 1 to 3 slimes for any budget, with a level spread of 2.
fn encounters() -> Definitions<Encounter> {
    Definitions::from_iter([(
        Id::from_name("Slimes"),
        Encounter {
            name: "Slimes".to_string(),
            description: String::new(),
            min_budget: 0,
            max_budget: None,
            max_level_spread: 2,
            enemies: vec![EncounterEnemy {
                monster: SLIME,
                min_count: 1,
                max_count: 3,
            }],
        },
    )])
}

/// The skill every squad unit knows, through its sword.
pub(super) const MELEE_ATTACK: Id<Skill> = Id::from_name("Melee Attack");

/// The skill every squad unit knows through its class, hitting everyone in a circle.
pub(super) const FIREBALL: Id<Skill> = Id::from_name("Fireball");

/// The skill every squad unit knows through its class, applying [AIM_EFFECT] to the caster.
pub(super) const AIM: Id<Skill> = Id::from_name("Aim");

/// Raises the damage of the next attack by 150 %, see [status_effects].
pub(super) const AIM_EFFECT: Id<StatusEffect> = Id::from_name("Aim");

/// [AIM_EFFECT]: +150 % damage, 1 charge, consumed by dealing damage, broken by moving and taking damage.
fn status_effects() -> Definitions<StatusEffect> {
    Definitions::from_iter([(
        AIM_EFFECT,
        StatusEffect {
            name: "Aim".to_string(),
            description: String::new(),
            modifiers: Modifiers {
                damage_percent: 150,
                ..Modifiers::default()
            },
            charges: 1,
            consumed_by: vec![Condition::DealingDamage],
            broken_by: vec![Condition::Move, Condition::TakingDamage],
        },
    )])
}

/// [MELEE_ATTACK], for 2 AP, on enemies, reaching across the whole map of [map] so tests need not
/// move the units first, [FIREBALL], for 2 AP, hitting everyone in a circle of radius 1 around any tile
/// within the same range, and [AIM], for 2 AP, on the caster only.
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
                effects: vec![SkillEffect::Damage { percent: 100 }],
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
                effects: vec![SkillEffect::Damage { percent: 100 }],
            },
        ),
        (
            AIM,
            Skill {
                name: "Aim".to_string(),
                description: String::new(),
                ap_cost: 2,
                min_range: 0,
                max_range: 0,
                can_target_enemies: false,
                can_target_allies: false,
                can_target_self: true,
                target_shape: TargetShape::Tile,
                effects: vec![SkillEffect::ApplyStatusEffect {
                    status_effect: AIM_EFFECT,
                    duration: None,
                }],
            },
        ),
    ])
}

/// Knights of the hooman race with a sword, the only units the [run] and its rewards offer.
fn unit_manifests() -> (UnitClassManifest, UnitRaceManifest, WeaponManifest) {
    let classes = Definitions::from_iter([(
        Id::from_name("Knight"),
        UnitClass {
            name: "Knight".to_string(),
            description: String::new(),
            base_stats: stats(),
            growth: StatGrowth::default(),
            starting_weapon: Id::from_name("Sword"),
            starting_skills: vec![FIREBALL, AIM],
        },
    )]);
    let races = Definitions::from_iter([(
        Id::from_name("hooman"),
        UnitRace {
            name: "hooman".to_string(),
            description: String::new(),
            base_stats: stats(),
            growth: StatGrowth::default(),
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
    (
        UnitClassManifest {
            definitions: classes,
            visuals: Default::default(),
        },
        UnitRaceManifest { definitions: races },
        WeaponManifest {
            definitions: weapons,
        },
    )
}

/// A run whose squad holds `size` units of the [unit_manifests].
fn run(size: usize, manifests: &(UnitClassManifest, UnitRaceManifest, WeaponManifest)) -> Run {
    let (classes, races, weapons) = manifests;
    let definitions = UnitDefinitions {
        classes: &classes.definitions,
        races: &races.definitions,
        weapons: &weapons.definitions,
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
    let row = |y, xs: std::ops::RangeInclusive<i32>| xs.map(|x| Hex::new(x, y)).collect();
    // Every tile lies on the map of radius 3.
    SpawnTiles::new(row(2, -3..=0), row(-1, -2..=1)).unwrap()
}

/// An app running only the battle rules, without the screen, in the squad selection.
pub(crate) fn app(squad_size: usize) -> App {
    let mut app = App::new();
    app.add_plugins((MinimalPlugins, StatesPlugin));
    app.insert_state(AppState::SquadSelection);
    app.add_sub_state::<SelectedUnitAction>();
    app.add_computed_state::<AttackMode>();
    app.init_state::<MapState>();
    app.add_message::<LoadMapCommand>();
    app.add_message::<UnloadMapCommand>();
    let manifests = unit_manifests();
    app.insert_resource(run(squad_size, &manifests));
    let (classes, races, weapons) = manifests;
    app.insert_resource(classes);
    app.insert_resource(races);
    app.insert_resource(weapons);
    app.insert_resource(MonsterManifest {
        definitions: monsters(Vec::new()),
        visuals: Default::default(),
    });
    app.insert_resource(EncounterManifest {
        definitions: encounters(),
    });
    app.insert_resource(SkillManifest {
        definitions: skills(),
    });
    app.insert_resource(StatusEffectManifest {
        definitions: status_effects(),
    });
    app.init_resource::<UnitEntities>();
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

/// What the map plugin does after [UnloadMapCommand::UnloadAndOpenSquadSelection]: the map is removed,
/// and the squad selection opens.
fn unload_map_and_open_squad_selection(app: &mut App) {
    app.world_mut().remove_resource::<GameMap>();
    app.world_mut()
        .resource_mut::<NextState<MapState>>()
        .set(MapState::Unloaded);
    app.update();
    app.world_mut()
        .resource_mut::<NextState<AppState>>()
        .set(AppState::SquadSelection);
    app.update();
}

/// From the squad selection of an [app] with a complete squad: starts a battle, wins it, and continues the
/// run, so the reward is offered in the squad selection.
pub(crate) fn win_and_continue(app: &mut App) {
    app.world_mut().write_message(StartBattleCommand);
    app.update();
    load_map(app, roomy_map());
    place_squad(app);
    app.world_mut().write_message(StartTurnsCommand);
    app.update();
    win_battle(app);
    app.world_mut().write_message(ContinueRunCommand);
    app.update();
    unload_map_and_open_squad_selection(app);
}

/// The map [battle_app] starts its battle on.
pub(super) fn roomy_map() -> GameMap {
    map(vec![roomy_spawn_tiles()])
}

/// An app in a started battle on a map with plenty of spawn positions.
pub(super) fn battle_app() -> App {
    let mut app = app(STARTING_SQUAD_SIZE);
    app.world_mut().write_message(StartBattleCommand);
    app.update();
    load_map(&mut app, roomy_map());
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

/// How much time passes in each update of an [ai_app].
pub(super) const AI_APP_FRAME: Duration = Duration::from_millis(100);

/// A [turns_app] whose enemies know [MELEE_ATTACK], which reaches across the whole map, so the AI attacks
/// without moving. Every update advances the time by [AI_APP_FRAME].
pub(super) fn ai_app() -> App {
    let mut app = app(STARTING_SQUAD_SIZE);
    app.insert_resource(TimeUpdateStrategy::ManualDuration(AI_APP_FRAME));
    app.world_mut()
        .resource_mut::<MonsterManifest>()
        .definitions = monsters(vec![MELEE_ATTACK]);
    app.world_mut().write_message(StartBattleCommand);
    app.update();
    load_map(&mut app, roomy_map());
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

/// Has the squad kill every enemy with [MELEE_ATTACK], through the commands, so the battle is won. A squad
/// unit out of action points ends its turn; the enemies end theirs on their own.
pub(super) fn win_battle(app: &mut App) {
    for _ in 0..100 {
        let battle = app.world().resource::<Battle>();
        if battle.outcome().is_some() {
            break;
        }
        let turn = battle.active_turn().unwrap();
        if battle.unit(turn.unit).unwrap().team == TeamId::Player {
            let target = enemy_positions(app)
                .into_iter()
                .find(|hex| {
                    battle
                        .unit_at(*hex)
                        .is_some_and(|unit| battle.is_alive(unit))
                })
                .unwrap();
            if turn.action_points >= 2 {
                app.world_mut().write_message(UseSkillCommand {
                    unit: turn.unit,
                    skill: MELEE_ATTACK,
                    target,
                });
            } else {
                app.world_mut()
                    .write_message(EndTurnCommand { unit: turn.unit });
            }
        }
        app.update();
    }
    assert_eq!(
        Some(BattleOutcome::Victory),
        app.world().resource::<Battle>().outcome()
    );
}

/// Has the active squad unit wipe out its own squad with a [FIREBALL], through the commands, so the battle
/// is lost. The squad stands next to each other on its spawn positions.
pub(super) fn lose_battle(app: &mut App) {
    let battle = app.world().resource::<Battle>();
    let map = app.world().resource::<GameMap>();
    let skills = &app.world().resource::<SkillManifest>().definitions;
    let unit = battle.active_turn().unwrap().unit;
    let target = battle
        .skill_targets(map, unit, FIREBALL, skills)
        .into_iter()
        .find(|hex| {
            battle
                .plan_skill(map, unit, FIREBALL, skills, *hex)
                .is_ok_and(|planned| planned.outcome == Some(BattleOutcome::Defeat))
        })
        .expect("no fireball wipes out the squad");

    app.world_mut().write_message(UseSkillCommand {
        unit,
        skill: FIREBALL,
        target,
    });
    app.update();
    assert_eq!(
        Some(BattleOutcome::Defeat),
        app.world().resource::<Battle>().outcome()
    );
}
