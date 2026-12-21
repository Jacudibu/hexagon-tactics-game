//! Game rules and the plain data they work on.
//!
//! This crate does not depend on Bevy. The optional `bevy` feature only adds derives,
//! so types can be used as resources or components without wrappers.

mod base_stats;
mod battle;
mod definitions;
mod encounter;
mod game_map;
mod id;
mod level;
mod pathfinding;
mod random;
mod run;
mod spawn_positions;
mod team;
mod unit;
mod unit_generation;
mod unit_stats;

pub use base_stats::BaseStats;
pub use battle::{
    ACTION_POINTS_PER_TURN, ActiveStatusEffect, AiCommand, AppliedStatusEffect, Battle,
    BattleOutcome, BattlePhase, BattleStartError, BattleUnit, BattleUnitId,
    CHARGE_PER_UNSPENT_ACTION_POINT, END_TURN_COST, EndedStatusEffect, MAX_FLUID_DEPTH,
    MOVEMENT_COST, MoveError, PlacementError, ReachableTile, SkillDefinitions, SkillError,
    SkillHit, SkillUse, StartTurnsError, TURN_THRESHOLD, Turn, TurnEnd, TurnError, UnitMove,
};
pub use definitions::{
    Condition, Definitions, FluidData, Modifiers, Monster, Skill, SkillEffect, StatusEffect,
    TargetShape, TileSurfaceData, UnitClass, UnitRace, Weapon,
};
pub use encounter::{
    Encounter, EncounterEnemy, EncounterError, EnemyDefinitions, FIRST_BATTLE_THREAT_BUDGET,
    GeneratedEnemy, THREAT_BUDGET_PER_BATTLE, Threat, generate_enemies, threat_budget,
};
pub use game_map::{Fluid, GameMap, TileData};
pub use hexx::Hex;
pub use hexx::storage::HexagonalMap;
pub use id::Id;
pub use level::{EXPERIENCE_PER_LEVEL, EXPERIENCE_PER_THREAT, ExperienceGain, LevelUp, StatGrowth};
pub use random::{Random, SeededRandom};
pub use run::{
    OFFER_SIZE, PickError, RewardError, Run, RunStage, STARTING_SQUAD_SIZE, SkipRewardError,
    StartBattleError,
};
pub use spawn_positions::{SpawnSide, SpawnTiles, TileOnBothSides};
pub use team::{TeamId, TeamOwner};
pub use unit::{Unit, UnitKind};
pub use unit_generation::{UnitDefinitions, UnitGenerationError, generate_unit};
pub use unit_stats::UnitStats;
