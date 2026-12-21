mod ai;
mod movement;
mod skill_use;
mod status_effects;
mod timeline;

use crate::pathfinding::{FindPathParams, Occupant, Occupants, find_path, reachable_tiles};
use crate::{
    Condition, EncounterError, EnemyDefinitions, GameMap, Random, SpawnSide, SpawnTiles, TeamId,
    Unit, generate_enemies,
};
pub use ai::AiCommand;
use hexx::Hex;
pub use movement::{MAX_FLUID_DEPTH, MOVEMENT_COST};
use movement::{MovementCost, max_steps, movement_cost};
pub use skill_use::{AppliedStatusEffect, SkillDefinitions, SkillError, SkillHit, SkillUse};
pub use status_effects::{ActiveStatusEffect, EndedStatusEffect};
use std::fmt::{Display, Formatter};
pub use timeline::{
    ACTION_POINTS_PER_TURN, CHARGE_PER_UNSPENT_ACTION_POINT, END_TURN_COST, TURN_THRESHOLD, Turn,
    TurnError,
};
use timeline::{NotEnoughActionPoints, Timeline};

/// Identifies a unit within one [Battle].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct BattleUnitId(usize);

/// A unit taking part in a battle.
///
/// Its stats in battle can differ from the unit's own: see [BattleUnit::stats].
#[derive(Debug, Clone, PartialEq)]
pub struct BattleUnit {
    pub unit: Unit,
    /// The squad's units are on the player's team, the monsters on the enemy team.
    pub team: TeamId,
    /// At most one of each status effect. They end with the battle.
    status_effects: Vec<ActiveStatusEffect>,
    /// What an enemy cost from the battle's threat budget, see [crate::Threat]. 0 for squad units.
    threat: u32,
}

impl BattleUnit {
    fn new(unit: Unit, team: TeamId) -> Self {
        Self {
            unit,
            team,
            status_effects: Vec::new(),
            threat: 0,
        }
    }
}

/// Where a unit was placed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Placement {
    unit: BattleUnitId,
    hex: Hex,
}

/// What is happening in a [Battle].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BattlePhase {
    /// The player places the squad units. Nobody takes turns yet.
    Placement,
    /// The units take turns, in the order of the timeline.
    Turns,
    /// The battle is over, see [BattleOutcome]. Nobody acts anymore.
    Ended(BattleOutcome),
}

/// How a [Battle] ended.
///
/// It is won when no living unit of the enemy team is left, and lost when no living unit of the player's
/// team is left. If both happen at once, the battle is lost.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BattleOutcome {
    Victory,
    Defeat,
}

/// One battle on a map: its units, where they stand and the spawn positions they were placed on.
///
/// The battle starts with the enemies placed. The squad units are then placed by the player.
/// Once every squad unit is placed, [Battle::start_turns] ends the placement, and the units take turns
/// in the order of a timeline based on their speed (see [TURN_THRESHOLD]).
#[derive(Debug, PartialEq)]
#[cfg_attr(feature = "bevy", derive(bevy_ecs::resource::Resource))]
pub struct Battle {
    spawn_tiles: SpawnTiles,
    units: Vec<BattleUnit>,
    /// Every placed unit, in the order it was placed. A tile holds at most one unit.
    ///
    /// A unit removed and placed again moves to the back. Enemies are placed when the battle starts,
    /// so they come before the squad units.
    placements: Vec<Placement>,
    /// Who acts when. `None` while the squad is being placed.
    timeline: Option<Timeline>,
    /// How the battle ended. `None` while it is ongoing.
    outcome: Option<BattleOutcome>,
}

impl Battle {
    /// Starts a battle on `map` with the `squad`, none of whose units are placed yet.
    ///
    /// Picks a random set of the map's spawn positions, generates enemies for `threat_budget`, no more
    /// than the set has enemy spawn positions (see [generate_enemies]), and places them on random enemy
    /// spawn positions of that set.
    pub fn start(
        map: &GameMap,
        squad: &[Unit],
        threat_budget: u32,
        enemies: EnemyDefinitions,
        random: &mut impl Random,
    ) -> Result<Self, BattleStartError> {
        let spawn_tiles = random
            .choose(&map.spawn_positions)
            .ok_or(BattleStartError::NoSpawnPositions)?
            .clone();

        if spawn_tiles.player().len() < squad.len() {
            return Err(BattleStartError::TooFewPlayerSpawnPositions {
                needed: squad.len(),
                available: spawn_tiles.player().len(),
            });
        }

        let enemies = generate_enemies(threat_budget, spawn_tiles.enemy().len(), enemies, random)
            .map_err(BattleStartError::Enemies)?;

        let mut battle = Self {
            spawn_tiles,
            units: Vec::new(),
            placements: Vec::new(),
            timeline: None,
            outcome: None,
        };

        let mut free_enemy_positions = battle.spawn_tiles.enemy().to_vec();
        for enemy in enemies {
            // There are no more enemies than positions, see generate_enemies.
            let index = random.below(free_enemy_positions.len() as u32) as usize;
            let hex = free_enemy_positions.swap_remove(index);
            let id = battle.add_unit(enemy.unit, TeamId::Enemy);
            battle.units[id.0].threat = enemy.threat;
            battle.placements.push(Placement { unit: id, hex });
        }

        for unit in squad {
            battle.add_unit(unit.clone(), TeamId::Player);
        }

        Ok(battle)
    }

    fn add_unit(&mut self, unit: Unit, team: TeamId) -> BattleUnitId {
        self.units.push(BattleUnit::new(unit, team));
        BattleUnitId(self.units.len() - 1)
    }

    /// What the dead enemies cost from the battle's threat budget together, see [crate::Threat].
    #[must_use]
    pub fn defeated_threat(&self) -> u32 {
        self.units
            .iter()
            .filter(|unit| unit.team == TeamId::Enemy && !unit.is_alive())
            .map(|unit| unit.threat)
            .sum()
    }

    /// The set of spawn positions this battle uses.
    #[must_use]
    pub fn spawn_tiles(&self) -> &SpawnTiles {
        &self.spawn_tiles
    }

    #[must_use]
    pub fn unit(&self, id: BattleUnitId) -> Option<&BattleUnit> {
        self.units.get(id.0)
    }

    /// Every unit of the battle, placed or not.
    pub fn units(&self) -> impl Iterator<Item = (BattleUnitId, &BattleUnit)> {
        self.units
            .iter()
            .enumerate()
            .map(|(index, unit)| (BattleUnitId(index), unit))
    }

    /// The units of the player's squad that are not placed yet.
    pub fn unplaced_squad_units(&self) -> impl Iterator<Item = (BattleUnitId, &BattleUnit)> {
        self.units()
            .filter(|(id, unit)| unit.team == TeamId::Player && self.position(*id).is_none())
    }

    /// Where the unit stands, or `None` if it is not placed.
    #[must_use]
    pub fn position(&self, id: BattleUnitId) -> Option<Hex> {
        self.placements
            .iter()
            .find(|placement| placement.unit == id)
            .map(|placement| placement.hex)
    }

    /// The unit standing on the tile at `hex`, if any.
    #[must_use]
    pub fn unit_at(&self, hex: Hex) -> Option<BattleUnitId> {
        self.placements
            .iter()
            .find(|placement| placement.hex == hex)
            .map(|placement| placement.unit)
    }

    /// The placed units with their positions, in the order they were placed.
    pub fn placed_units(&self) -> impl Iterator<Item = (BattleUnitId, Hex)> {
        self.placements
            .iter()
            .map(|placement| (placement.unit, placement.hex))
    }

    /// The spawn positions of `side` no unit stands on.
    pub fn free_spawn_positions(&self, side: SpawnSide) -> impl Iterator<Item = Hex> {
        self.spawn_tiles
            .tiles(side)
            .iter()
            .copied()
            .filter(|hex| self.unit_at(*hex).is_none())
    }

    /// Places a squad unit on a free player spawn position. It goes to the back of the placement order.
    ///
    /// Nothing changes if placing fails.
    pub fn place(&mut self, id: BattleUnitId, hex: Hex) -> Result<(), PlacementError> {
        self.check_squad_unit(id)?;
        if self.position(id).is_some() {
            return Err(PlacementError::AlreadyPlaced);
        }
        if self.spawn_tiles.side_of(hex) != Some(SpawnSide::Player) {
            return Err(PlacementError::NotAPlayerSpawnPosition);
        }
        if let Some(occupant) = self.unit_at(hex) {
            return Err(PlacementError::Occupied(occupant));
        }

        self.placements.push(Placement { unit: id, hex });
        Ok(())
    }

    /// Takes a placed squad unit off the map, so it can be placed again. Returns where it stood.
    ///
    /// Nothing changes if removing fails.
    pub fn remove(&mut self, id: BattleUnitId) -> Result<Hex, PlacementError> {
        self.check_squad_unit(id)?;
        let index = self
            .placements
            .iter()
            .position(|placement| placement.unit == id)
            .ok_or(PlacementError::NotPlaced)?;

        Ok(self.placements.remove(index).hex)
    }

    fn check_squad_unit(&self, id: BattleUnitId) -> Result<(), PlacementError> {
        if self.phase() != BattlePhase::Placement {
            return Err(PlacementError::PlacementOver);
        }
        match self.unit(id) {
            None => Err(PlacementError::UnknownUnit),
            Some(unit) if unit.team != TeamId::Player => Err(PlacementError::NotASquadUnit),
            Some(_) => Ok(()),
        }
    }
}

impl Battle {
    #[must_use]
    pub fn phase(&self) -> BattlePhase {
        if let Some(outcome) = self.outcome {
            BattlePhase::Ended(outcome)
        } else if self.timeline.is_some() {
            BattlePhase::Turns
        } else {
            BattlePhase::Placement
        }
    }

    /// How the battle ended, or `None` while it is ongoing.
    #[must_use]
    pub fn outcome(&self) -> Option<BattleOutcome> {
        self.outcome
    }

    /// How the battle would end if the units `dying` died, besides those already dead, or `None` if it would
    /// go on: lost without a living unit of the player's team, won without a living unit of the enemy team.
    /// Losing comes first, so wiping out both teams at once is a defeat.
    fn outcome_if_dying(&self, dying: &[BattleUnitId]) -> Option<BattleOutcome> {
        let has_living_units = |team: TeamId| {
            self.units()
                .any(|(id, unit)| unit.team == team && unit.is_alive() && !dying.contains(&id))
        };
        if !has_living_units(TeamId::Player) {
            Some(BattleOutcome::Defeat)
        } else if !has_living_units(TeamId::Enemy) {
            Some(BattleOutcome::Victory)
        } else {
            None
        }
    }

    /// Ends the battle if one side has no living units left, see [BattleOutcome]. Call this after
    /// everything that can kill a unit. Returns the outcome if the battle has ended, now or before.
    fn check_outcome(&mut self) -> Option<BattleOutcome> {
        if self.outcome.is_none() {
            self.outcome = self.outcome_if_dying(&[]);
        }
        self.outcome
    }

    /// Why no unit can act now.
    fn no_turn_error(&self) -> TurnError {
        if self.outcome.is_some() {
            TurnError::BattleOver
        } else if self.timeline.is_some() {
            TurnError::NoActiveUnit
        } else {
            TurnError::TurnsNotStarted
        }
    }

    /// Ends the placement and starts the timeline with every placed unit, so the first turn starts.
    /// Returns that turn, which is `None` only if the battle has no units.
    ///
    /// Every squad unit must be placed. Nothing changes if starting fails.
    pub fn start_turns(&mut self) -> Result<Option<Turn>, StartTurnsError> {
        if self.phase() != BattlePhase::Placement {
            return Err(StartTurnsError::AlreadyStarted);
        }
        if self.unplaced_squad_units().next().is_some() {
            return Err(StartTurnsError::UnplacedSquadUnits);
        }

        let placement_order = self.placed_units().map(|(unit, _)| unit);
        let timeline = Timeline::start(placement_order, &self.units);
        let first = timeline.active();
        self.timeline = Some(timeline);
        Ok(first)
    }

    /// The turn of the unit that acts now, or `None` while placing, once the battle has ended or if no unit
    /// can act.
    #[must_use]
    pub fn active_turn(&self) -> Option<Turn> {
        if self.outcome.is_some() {
            return None;
        }
        self.timeline.as_ref().and_then(Timeline::active)
    }

    /// The unit's charge time on the timeline, or `None` while placing.
    #[must_use]
    pub fn charge_time(&self, id: BattleUnitId) -> Option<u32> {
        self.timeline.as_ref()?.charge_time(id)
    }

    /// The units whose turns come next, starting with the active unit, without changing the battle.
    ///
    /// Assumes every unit ends its turn with the action points it has: the active unit with what it
    /// has left, everyone else with all of theirs, and that status effects only run out by their
    /// durations. A unit can appear more than once. Empty while placing and once the battle has ended.
    #[must_use]
    pub fn upcoming_turns(&self, count: usize) -> Vec<BattleUnitId> {
        if self.outcome.is_some() {
            return Vec::new();
        }
        self.timeline
            .as_ref()
            .map(|timeline| timeline.upcoming(count, &self.units))
            .unwrap_or_default()
    }

    /// Ends the turn of the active unit `id` and starts the next unit's turn, see [TurnEnd].
    /// See [END_TURN_COST] and [CHARGE_PER_UNSPENT_ACTION_POINT] for what ending a turn costs.
    ///
    /// The durations of the unit's status effects tick down before the next turn is picked, so a status
    /// effect ending now no longer changes the turn order.
    ///
    /// Nothing changes if ending fails.
    pub fn end_turn(&mut self, id: BattleUnitId) -> Result<TurnEnd, TurnError> {
        self.active_turn_mut(id)?;
        if self.timeline.is_none() {
            return Err(TurnError::TurnsNotStarted);
        }
        let ended = self
            .units
            .get_mut(id.0)
            .map(BattleUnit::tick_status_effects)
            .unwrap_or_default();
        let next = self
            .timeline
            .as_mut()
            .ok_or(TurnError::TurnsNotStarted)?
            .end_turn(id, &self.units)?;
        Ok(TurnEnd {
            next,
            ended_status_effects: EndedStatusEffect::of(id, ended).collect(),
        })
    }
}

/// The end of a unit's turn, and what it led to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TurnEnd {
    /// The turn that starts next, `None` only if no unit can act anymore.
    pub next: Option<Turn>,
    /// The status effects of the unit that ran out of turns.
    pub ended_status_effects: Vec<EndedStatusEffect>,
}

/// A move of the active unit along a path, and what it costs.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UnitMove {
    /// Every tile of the path, from where the unit stood to where it ends up.
    pub path: Vec<Hex>,
    /// The action points spent on steps that the movement left in the turn did not cover.
    pub action_points: u32,
    /// The unit's status effects that moving ends, see [Condition::Move].
    pub ended_status_effects: Vec<EndedStatusEffect>,
}

/// A tile the active unit can move to, and the action points that move costs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ReachableTile {
    pub hex: Hex,
    pub action_points: u32,
}

impl Battle {
    /// Where the active unit `id` would move to reach `to`, and what it would cost, without moving it.
    ///
    /// The path is the shortest one. It passes through allies and corpses but never through living enemies, and
    /// never ends on a tile another unit stands on. Height differences up and down are limited by the unit's `jump`,
    /// and fluids deeper than [MAX_FLUID_DEPTH] cannot be entered. Steps beyond the movement left in the
    /// turn are bought automatically, see [MOVEMENT_COST].
    pub fn plan_move(
        &self,
        map: &GameMap,
        id: BattleUnitId,
        to: Hex,
    ) -> Result<UnitMove, MoveError> {
        self.plan(map, id, to).map(|(unit_move, _)| unit_move)
    }

    /// Moves the active unit `id` to `to`, as planned by [Battle::plan_move], and spends what it costs.
    /// Moving is a [Condition::Move] for the unit's status effects.
    ///
    /// Nothing changes if moving fails.
    pub fn move_unit(
        &mut self,
        map: &GameMap,
        id: BattleUnitId,
        to: Hex,
    ) -> Result<UnitMove, MoveError> {
        let (mut unit_move, cost) = self.plan(map, id, to)?;

        let turn = self.active_turn_mut(id)?;
        turn.spend_action_points(cost.action_points)?;
        turn.movement_left = cost.movement_left;

        if let Some(placement) = self
            .placements
            .iter_mut()
            .find(|placement| placement.unit == id)
        {
            placement.hex = to;
        }
        if let Some(unit) = self.units.get_mut(id.0) {
            let ended: Vec<EndedStatusEffect> =
                EndedStatusEffect::of(id, unit.trigger(Condition::Move)).collect();
            debug_assert_eq!(unit_move.ended_status_effects, ended);
            unit_move.ended_status_effects = ended;
        }
        Ok(unit_move)
    }

    fn plan(
        &self,
        map: &GameMap,
        id: BattleUnitId,
        to: Hex,
    ) -> Result<(UnitMove, MovementCost), MoveError> {
        let (turn, from, unit) = self.mover(id)?;
        let occupants = self.occupants_for(id);
        let path = find_path(map, from, to, path_params(unit, u32::MAX, &occupants))
            .filter(|path| path.steps() > 0)
            .ok_or(MoveError::Unreachable)?;
        let cost = movement_cost(&turn, unit.stats().movement, path.steps())
            .ok_or(MoveError::NotEnoughActionPoints)?;

        let unit_move = UnitMove {
            path: path.into_tiles(),
            action_points: cost.action_points,
            ended_status_effects: EndedStatusEffect::of(id, unit.clone().trigger(Condition::Move))
                .collect(),
        };
        Ok((unit_move, cost))
    }

    /// Every tile the active unit `id` can move to in its turn, with what moving there costs.
    /// Empty if `id` is not the active unit.
    #[must_use]
    pub fn reachable_tiles(&self, map: &GameMap, id: BattleUnitId) -> Vec<ReachableTile> {
        let Ok((turn, from, unit)) = self.mover(id) else {
            return Vec::new();
        };
        let movement = unit.stats().movement;
        let occupants = self.occupants_for(id);
        let params = path_params(unit, max_steps(&turn, movement), &occupants);

        let mut tiles: Vec<ReachableTile> = reachable_tiles(map, from, params)
            .into_iter()
            .filter_map(|(hex, steps)| {
                movement_cost(&turn, movement, steps).map(|cost| ReachableTile {
                    hex,
                    action_points: cost.action_points,
                })
            })
            .collect();
        // The search returns the tiles in no particular order.
        tiles.sort_by_key(|tile| (tile.action_points, tile.hex.x, tile.hex.y));
        tiles
    }

    /// The turn, position and unit of `id`, if it is the active unit.
    fn mover(&self, id: BattleUnitId) -> Result<(Turn, Hex, &BattleUnit), MoveError> {
        let turn = self.active_turn().ok_or_else(|| self.no_turn_error())?;
        if turn.unit != id {
            return Err(TurnError::NotTheActiveUnit(turn.unit).into());
        }
        // Every unit taking turns is placed and is one of the battle's units.
        let from = self.position(id).ok_or(MoveError::Unreachable)?;
        let unit = self.unit(id).ok_or(MoveError::Unreachable)?;
        Ok((turn, from, unit))
    }

    /// The active turn, to spend its action points. Fails if it is not `id`'s turn or the battle has ended.
    fn active_turn_mut(&mut self, id: BattleUnitId) -> Result<&mut Turn, TurnError> {
        if self.outcome.is_some() {
            return Err(TurnError::BattleOver);
        }
        self.timeline
            .as_mut()
            .ok_or(TurnError::TurnsNotStarted)?
            .active_turn_mut(id)
    }

    /// What stands in the way of unit `id` when it moves: its allies and corpses of either team can be passed,
    /// its living enemies cannot.
    fn occupants_for(&self, id: BattleUnitId) -> Occupants {
        let Some(mover) = self.unit(id) else {
            return Occupants::new();
        };
        self.placed_units()
            .filter(|(other, _)| *other != id)
            .filter_map(|(other, hex)| {
                let other = self.unit(other)?;
                let occupant = if other.is_alive() && other.team.is_enemy_of(mover.team) {
                    Occupant::Blocking
                } else {
                    Occupant::Passable
                };
                Some((hex, occupant))
            })
            .collect()
    }
}

fn path_params<'a>(
    unit: &BattleUnit,
    max_distance: u32,
    occupants: &'a Occupants,
) -> FindPathParams<'a> {
    FindPathParams {
        max_distance,
        max_jump: unit.stats().jump,
        max_fluid_height: MAX_FLUID_DEPTH,
        occupants,
    }
}

/// Why a unit could not move.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MoveError {
    /// It is not the unit's turn.
    NotItsTurn(TurnError),
    /// No path leads from the unit to the tile, or the unit already stands on it.
    Unreachable,
    /// The path is longer than the unit can move with the action points it has left.
    NotEnoughActionPoints,
}

impl From<TurnError> for MoveError {
    fn from(error: TurnError) -> Self {
        Self::NotItsTurn(error)
    }
}

impl From<NotEnoughActionPoints> for MoveError {
    fn from(_: NotEnoughActionPoints) -> Self {
        Self::NotEnoughActionPoints
    }
}

impl Display for MoveError {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::NotItsTurn(error) => write!(f, "{error}"),
            Self::Unreachable => write!(f, "the unit cannot get to the tile"),
            Self::NotEnoughActionPoints => {
                write!(
                    f,
                    "the unit has not enough action points left to move that far"
                )
            }
        }
    }
}

impl std::error::Error for MoveError {}

/// Why a battle could not be started. Each case means the map or the data files are not set up properly.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BattleStartError {
    /// The map has no set of spawn positions.
    NoSpawnPositions,
    /// The picked set has fewer player spawn positions than the squad has units.
    TooFewPlayerSpawnPositions { needed: usize, available: usize },
    /// No enemies could be generated.
    Enemies(EncounterError),
}

impl Display for BattleStartError {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::NoSpawnPositions => write!(f, "the map has no spawn positions"),
            Self::TooFewPlayerSpawnPositions { needed, available } => write!(
                f,
                "the spawn position set has {available} player spawn positions, but the squad needs {needed}"
            ),
            Self::Enemies(error) => write!(f, "the enemies could not be generated: {error}"),
        }
    }
}

impl std::error::Error for BattleStartError {}

/// Why the turns of a battle could not be started.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StartTurnsError {
    /// Some squad units are not placed yet.
    UnplacedSquadUnits,
    /// The turns have started already.
    AlreadyStarted,
}

impl Display for StartTurnsError {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::UnplacedSquadUnits => write!(f, "not every squad unit is placed yet"),
            Self::AlreadyStarted => write!(f, "the turns have started already"),
        }
    }
}

impl std::error::Error for StartTurnsError {}

/// Why a unit could not be placed or removed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PlacementError {
    /// The battle has no unit with this id.
    UnknownUnit,
    /// Only squad units are placed by the player.
    NotASquadUnit,
    /// The unit already stands on the map. Remove it first.
    AlreadyPlaced,
    /// The unit is not on the map, so it cannot be removed.
    NotPlaced,
    /// The tile is not a player spawn position of the battle's set.
    NotAPlayerSpawnPosition,
    /// Another unit stands on the tile.
    Occupied(BattleUnitId),
    /// The turns have started, so units cannot be placed or removed anymore.
    PlacementOver,
}

impl Display for PlacementError {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::UnknownUnit => write!(f, "the battle has no such unit"),
            Self::NotASquadUnit => write!(f, "the unit is not part of the squad"),
            Self::AlreadyPlaced => write!(f, "the unit is already placed"),
            Self::NotPlaced => write!(f, "the unit is not placed"),
            Self::NotAPlayerSpawnPosition => write!(f, "the tile is not a player spawn position"),
            Self::Occupied(unit) => write!(f, "unit {unit:?} already stands on the tile"),
            Self::PlacementOver => write!(f, "the placement is over"),
        }
    }
}

impl std::error::Error for PlacementError {}

/// Shortcuts for tests outside the battle module, which need a battle in a certain state without playing it.
#[cfg(test)]
impl Battle {
    pub(crate) fn unit_mut(&mut self, id: BattleUnitId) -> &mut BattleUnit {
        &mut self.units[id.0]
    }

    pub(crate) fn apply_status_effect(&mut self, id: BattleUnitId, effect: ActiveStatusEffect) {
        self.units[id.0].apply_status_effect(effect);
    }

    pub(crate) fn end(&mut self, outcome: BattleOutcome) {
        self.outcome = Some(outcome);
    }
}

#[cfg(test)]
mod tests {
    use super::{
        ACTION_POINTS_PER_TURN, Battle, BattleOutcome, BattlePhase, BattleStartError, BattleUnitId,
        MOVEMENT_COST, MoveError, PlacementError, ReachableTile, SkillDefinitions, SkillError,
        SkillHit, SkillUse, StartTurnsError, TURN_THRESHOLD, Turn, TurnError,
    };
    use crate::encounter::test_fixtures::{SLIME, TestEnemies};
    use crate::random::FixedRandom;
    use crate::unit_generation::test_fixtures::TestDefinitions;
    use crate::{
        Definitions, EncounterError, GameMap, Hex, HexagonalMap, Id, SeededRandom, Skill,
        SkillEffect, SpawnSide, SpawnTiles, StatusEffect, TargetShape, TeamId, TileData, Unit,
        UnitKind, generate_unit,
    };
    use pretty_assertions::assert_eq;
    use std::sync::LazyLock;

    fn hexes(coordinates: &[(i32, i32)]) -> Vec<Hex> {
        coordinates.iter().map(|(x, y)| Hex::new(*x, *y)).collect()
    }

    fn spawn_tiles(player: &[(i32, i32)], enemy: &[(i32, i32)]) -> SpawnTiles {
        SpawnTiles::new(hexes(player), hexes(enemy)).unwrap()
    }

    pub(super) fn map(spawn_positions: Vec<SpawnTiles>) -> GameMap {
        GameMap {
            radius: 5,
            tiles: HexagonalMap::new(Hex::ZERO, 5, |_| TileData {
                height: 1,
                surface: Id::from_name("Grass"),
                fluid: None,
            }),
            spawn_positions,
        }
    }

    /// A set with room for three squad units and the most enemies.
    fn roomy_set(offset: i32) -> SpawnTiles {
        spawn_tiles(
            &[(-2, offset), (-1, offset), (0, offset)],
            &[(1, offset), (2, offset), (3, offset - 1), (2, offset - 1)],
        )
    }

    /// The threat budget the tests' battles start with.
    const BUDGET: u32 = 10;

    /// 1 to 3 level 1 slimes, see [TestEnemies::one_to_three_slimes]. Starting a battle draws the spawn
    /// position set, the template, the number of slimes and then their positions.
    fn enemies() -> TestEnemies {
        TestEnemies::one_to_three_slimes()
    }

    fn squad(size: usize) -> Vec<Unit> {
        let definitions = TestDefinitions::varied();
        let mut random = SeededRandom::from_seed(3);
        (0..size)
            .map(|_| generate_unit(&mut random, definitions.as_unit_definitions()).unwrap())
            .collect()
    }

    fn start(map: &GameMap, squad_size: usize, random: &mut FixedRandom) -> Battle {
        Battle::start(
            map,
            &squad(squad_size),
            BUDGET,
            enemies().as_enemy_definitions(),
            random,
        )
        .unwrap()
    }

    /// A battle on one set with the given spawn positions and one enemy on the first enemy position.
    fn battle(player: &[(i32, i32)], enemy: &[(i32, i32)], squad_size: usize) -> Battle {
        let map = map(vec![spawn_tiles(player, enemy)]);
        // Set 0, the template, one enemy, on enemy position 0.
        start(&map, squad_size, &mut FixedRandom::new([0, 0, 0, 0]))
    }

    fn squad_ids(battle: &Battle) -> Vec<BattleUnitId> {
        battle
            .units()
            .filter(|(_, unit)| unit.team == TeamId::Player)
            .map(|(id, _)| id)
            .collect()
    }

    #[test]
    fn same_seed_picks_same_set_and_places_same_enemies() {
        let map = map(vec![roomy_set(0), roomy_set(-2), roomy_set(2)]);
        let squad = squad(3);

        for seed in 0..20 {
            let first = Battle::start(
                &map,
                &squad,
                BUDGET,
                enemies().as_enemy_definitions(),
                &mut SeededRandom::from_seed(seed),
            );
            let second = Battle::start(
                &map,
                &squad,
                BUDGET,
                enemies().as_enemy_definitions(),
                &mut SeededRandom::from_seed(seed),
            );

            assert_eq!(first, second);
        }
    }

    #[test]
    fn battle_uses_drawn_spawn_position_set() {
        let map = map(vec![roomy_set(0), roomy_set(-2), roomy_set(2)]);

        let battle = start(&map, 3, &mut FixedRandom::new([2, 0, 0, 0]));

        assert_eq!(&roomy_set(2), battle.spawn_tiles());
    }

    #[test]
    fn drawn_number_of_slimes_stand_on_drawn_enemy_spawn_positions() {
        let map = map(vec![roomy_set(0)]);
        // Set 0, the template, three enemies, then the remaining enemy positions at index 3, 0 and 0.
        let battle = start(&map, 3, &mut FixedRandom::new([0, 0, 2, 3, 0, 0]));

        let enemies: Vec<(BattleUnitId, Hex)> = battle
            .placed_units()
            .filter(|(id, _)| battle.unit(*id).unwrap().team == TeamId::Enemy)
            .collect();
        let positions: Vec<Hex> = enemies.iter().map(|(_, hex)| *hex).collect();
        let enemy_tiles = roomy_set(0).enemy().to_vec();
        // Removing index 0 moves the last position into its place.
        assert_eq!(
            vec![enemy_tiles[3], enemy_tiles[0], enemy_tiles[2]],
            positions
        );
        for (id, _) in enemies {
            assert_eq!(UnitKind::Monster(SLIME), battle.unit(id).unwrap().unit.kind);
        }
    }

    #[test]
    fn enemy_count_stays_within_limits() {
        let map = map(vec![roomy_set(0)]);

        for seed in 0..50 {
            let battle = Battle::start(
                &map,
                &squad(3),
                BUDGET,
                enemies().as_enemy_definitions(),
                &mut SeededRandom::from_seed(seed),
            )
            .unwrap();
            let enemies = battle.placed_units().count() as u32;

            assert!((1..=3).contains(&enemies), "{enemies}");
        }
    }

    #[test]
    fn squad_units_start_unplaced() {
        let squad = squad(3);
        let map = map(vec![roomy_set(0)]);

        let battle = Battle::start(
            &map,
            &squad,
            BUDGET,
            enemies().as_enemy_definitions(),
            &mut FixedRandom::new([0, 0, 0, 0]),
        )
        .unwrap();

        let unplaced: Vec<Unit> = battle
            .unplaced_squad_units()
            .map(|(_, unit)| unit.unit.clone())
            .collect();
        assert_eq!(squad, unplaced);
    }

    #[test]
    fn squad_units_are_on_the_players_team() {
        let squad = squad(3);
        let map = map(vec![roomy_set(0)]);

        let battle = Battle::start(
            &map,
            &squad,
            BUDGET,
            enemies().as_enemy_definitions(),
            &mut FixedRandom::new([0, 0, 0, 0]),
        )
        .unwrap();

        let squad_teams: Vec<TeamId> = battle
            .unplaced_squad_units()
            .map(|(_, unit)| unit.team)
            .collect();
        assert_eq!(vec![TeamId::Player; 3], squad_teams);
    }

    #[test]
    fn monsters_are_on_the_enemy_team() {
        let map = map(vec![roomy_set(0)]);
        // Set 0, the template, three enemies.
        let battle = start(&map, 3, &mut FixedRandom::new([0, 0, 2, 0, 0, 0]));

        let monsters: Vec<TeamId> = battle
            .units()
            .filter(|(_, unit)| matches!(unit.unit.kind, UnitKind::Monster(_)))
            .map(|(_, unit)| unit.team)
            .collect();
        assert_eq!(vec![TeamId::Enemy; 3], monsters);
    }

    #[test]
    fn squad_units_are_allies_and_monsters_their_enemies() {
        let battle = battle(&[(0, 0), (1, 0)], &[(0, 2)], 2);
        let units = squad_ids(&battle);
        let enemy = battle.unit_at(Hex::new(0, 2)).unwrap();
        let team = |id| battle.unit(id).unwrap().team;

        assert!(team(units[0]).is_ally_of(team(units[1])));
        assert!(team(units[0]).is_enemy_of(team(enemy)));
        assert!(team(enemy).is_enemy_of(team(units[1])));
    }

    #[test]
    fn map_without_spawn_position_set_is_an_error() {
        let result = Battle::start(
            &map(Vec::new()),
            &squad(3),
            BUDGET,
            enemies().as_enemy_definitions(),
            &mut FixedRandom::new([0, 0, 0, 0]),
        );

        assert_eq!(Err(BattleStartError::NoSpawnPositions), result);
    }

    #[test]
    fn too_few_player_spawn_positions_for_the_squad_is_an_error() {
        let map = map(vec![spawn_tiles(&[(0, 0), (1, 0)], &[(0, 2)])]);

        let result = Battle::start(
            &map,
            &squad(3),
            BUDGET,
            enemies().as_enemy_definitions(),
            &mut FixedRandom::new([0, 0, 0, 0]),
        );

        assert_eq!(
            Err(BattleStartError::TooFewPlayerSpawnPositions {
                needed: 3,
                available: 2
            }),
            result
        );
    }

    #[test]
    fn there_are_never_more_enemies_than_enemy_spawn_positions() {
        let map = map(vec![spawn_tiles(
            &[(0, 0), (1, 0), (2, 0)],
            &[(0, 2), (1, 2)],
        )]);

        for seed in 0..50 {
            let battle = Battle::start(
                &map,
                &squad(3),
                BUDGET,
                enemies().as_enemy_definitions(),
                &mut SeededRandom::from_seed(seed),
            )
            .unwrap();

            assert!(battle.placed_units().count() <= 2);
        }
    }

    #[test]
    fn enemies_that_do_not_fit_the_enemy_spawn_positions_are_an_error() {
        let map = map(vec![spawn_tiles(&[(0, 0), (1, 0), (2, 0)], &[])]);

        let result = Battle::start(
            &map,
            &squad(3),
            BUDGET,
            enemies().as_enemy_definitions(),
            &mut FixedRandom::new([0, 0, 0]),
        );

        assert_eq!(
            Err(BattleStartError::Enemies(
                EncounterError::NoFittingEncounter {
                    budget: BUDGET,
                    max_enemies: 0
                }
            )),
            result
        );
    }

    #[test]
    fn empty_spawn_position_set_is_an_error() {
        let map = map(vec![SpawnTiles::default()]);

        let result = Battle::start(
            &map,
            &squad(3),
            BUDGET,
            enemies().as_enemy_definitions(),
            &mut FixedRandom::new([0, 0, 0, 0]),
        );

        assert_eq!(
            Err(BattleStartError::TooFewPlayerSpawnPositions {
                needed: 3,
                available: 0
            }),
            result
        );
    }

    #[test]
    fn enemies_cost_no_more_than_the_threat_budget_and_count_when_defeated() {
        let map = map(vec![roomy_set(0)]);
        let enemies = TestEnemies::slime_pack();

        for seed in 0..50 {
            let mut battle = Battle::start(
                &map,
                &squad(3),
                BUDGET,
                enemies.as_enemy_definitions(),
                &mut SeededRandom::from_seed(seed),
            )
            .unwrap();
            let enemy_ids: Vec<BattleUnitId> = battle
                .units()
                .filter(|(_, unit)| unit.team == TeamId::Enemy)
                .map(|(id, _)| id)
                .collect();
            let threat = |battle: &Battle, id| {
                let unit = &battle.unit(id).unwrap().unit;
                enemies.monsters.get(SLIME).unwrap().threat.cost(unit.level)
            };
            let total: u32 = enemy_ids.iter().map(|id| threat(&battle, *id)).sum();
            assert!(total <= BUDGET, "{total}");
            assert_eq!(0, battle.defeated_threat());

            let first = enemy_ids[0];
            battle.unit_mut(first).unit.current_health = 0;
            assert_eq!(threat(&battle, first), battle.defeated_threat());

            for id in &enemy_ids {
                battle.unit_mut(*id).unit.current_health = 0;
            }
            assert_eq!(total, battle.defeated_threat());
        }
    }

    #[test]
    fn dead_squad_units_add_no_threat() {
        let mut battle = battle(&[(0, 0)], &[(0, 2)], 1);
        let unit = squad_ids(&battle)[0];

        battle.unit_mut(unit).unit.current_health = 0;

        assert_eq!(0, battle.defeated_threat());
    }

    #[test]
    fn placing_a_unit_on_a_free_player_spawn_position_works() {
        let mut battle = battle(&[(0, 0), (1, 0)], &[(0, 2)], 1);
        let unit = squad_ids(&battle)[0];

        battle.place(unit, Hex::new(1, 0)).unwrap();

        assert_eq!(Some(Hex::new(1, 0)), battle.position(unit));
        assert_eq!(Some(unit), battle.unit_at(Hex::new(1, 0)));
        assert_eq!(0, battle.unplaced_squad_units().count());
        assert_eq!(
            vec![Hex::new(0, 0)],
            battle
                .free_spawn_positions(SpawnSide::Player)
                .collect::<Vec<_>>()
        );
    }

    #[test]
    fn placing_a_unit_on_an_occupied_tile_fails() {
        let mut battle = battle(&[(0, 0), (1, 0)], &[(0, 2)], 2);
        let units = squad_ids(&battle);
        battle.place(units[0], Hex::new(0, 0)).unwrap();

        let result = battle.place(units[1], Hex::new(0, 0));

        assert_eq!(Err(PlacementError::Occupied(units[0])), result);
        assert_eq!(None, battle.position(units[1]));
    }

    #[test]
    fn placing_a_unit_on_an_enemy_spawn_position_fails() {
        let mut battle = battle(&[(0, 0)], &[(0, 2), (1, 2)], 1);
        let unit = squad_ids(&battle)[0];

        // The enemy stands on (0, 2), so (1, 2) is a free enemy spawn position.
        let result = battle.place(unit, Hex::new(1, 2));

        assert_eq!(Err(PlacementError::NotAPlayerSpawnPosition), result);
        assert_eq!(None, battle.position(unit));
    }

    #[test]
    fn placing_a_unit_on_a_non_spawn_tile_fails() {
        let mut battle = battle(&[(0, 0)], &[(0, 2)], 1);
        let unit = squad_ids(&battle)[0];

        let result = battle.place(unit, Hex::new(-1, 0));

        assert_eq!(Err(PlacementError::NotAPlayerSpawnPosition), result);
        assert_eq!(None, battle.position(unit));
    }

    #[test]
    fn placing_a_placed_unit_again_fails() {
        let mut battle = battle(&[(0, 0), (1, 0)], &[(0, 2)], 1);
        let unit = squad_ids(&battle)[0];
        battle.place(unit, Hex::new(0, 0)).unwrap();

        let result = battle.place(unit, Hex::new(1, 0));

        assert_eq!(Err(PlacementError::AlreadyPlaced), result);
        assert_eq!(Some(Hex::new(0, 0)), battle.position(unit));
    }

    #[test]
    fn enemies_cannot_be_placed_or_removed() {
        let mut battle = battle(&[(0, 0)], &[(0, 2)], 1);
        let enemy = battle.unit_at(Hex::new(0, 2)).unwrap();

        assert_eq!(
            Err(PlacementError::NotASquadUnit),
            battle.place(enemy, Hex::new(0, 0))
        );
        assert_eq!(Err(PlacementError::NotASquadUnit), battle.remove(enemy));
        assert_eq!(Some(Hex::new(0, 2)), battle.position(enemy));
    }

    #[test]
    fn a_placed_unit_can_be_removed_and_placed_again() {
        let mut battle = battle(&[(0, 0), (1, 0)], &[(0, 2)], 1);
        let unit = squad_ids(&battle)[0];
        battle.place(unit, Hex::new(0, 0)).unwrap();

        assert_eq!(Ok(Hex::new(0, 0)), battle.remove(unit));
        assert_eq!(None, battle.position(unit));
        assert_eq!(None, battle.unit_at(Hex::new(0, 0)));
        assert_eq!(1, battle.unplaced_squad_units().count());

        battle.place(unit, Hex::new(1, 0)).unwrap();
        assert_eq!(Some(Hex::new(1, 0)), battle.position(unit));
    }

    #[test]
    fn removing_an_unplaced_unit_fails() {
        let mut battle = battle(&[(0, 0)], &[(0, 2)], 1);
        let unit = squad_ids(&battle)[0];

        assert_eq!(Err(PlacementError::NotPlaced), battle.remove(unit));
    }

    #[test]
    fn enemies_come_first_in_placement_order() {
        let mut battle = battle(&[(0, 0), (1, 0)], &[(0, 2)], 1);
        let unit = squad_ids(&battle)[0];
        let enemy = battle.unit_at(Hex::new(0, 2)).unwrap();

        battle.place(unit, Hex::new(0, 0)).unwrap();

        let order: Vec<BattleUnitId> = battle.placed_units().map(|(id, _)| id).collect();
        assert_eq!(vec![enemy, unit], order);
    }

    #[test]
    fn a_unit_placed_again_goes_to_the_back_of_the_placement_order() {
        let mut battle = battle(&[(0, 0), (1, 0), (2, 0)], &[(0, 2)], 2);
        let units = squad_ids(&battle);
        let enemy = battle.unit_at(Hex::new(0, 2)).unwrap();
        battle.place(units[0], Hex::new(0, 0)).unwrap();
        battle.place(units[1], Hex::new(1, 0)).unwrap();

        battle.remove(units[0]).unwrap();
        battle.place(units[0], Hex::new(2, 0)).unwrap();

        let order: Vec<BattleUnitId> = battle.placed_units().map(|(id, _)| id).collect();
        assert_eq!(vec![enemy, units[1], units[0]], order);
    }

    /// A battle with one enemy and a squad of two units, both placed: the first one on (0, 0).
    fn placed_battle() -> Battle {
        let mut battle = battle(&[(0, 0), (1, 0)], &[(0, 2)], 2);
        let units = squad_ids(&battle);
        battle.place(units[0], Hex::new(0, 0)).unwrap();
        battle.place(units[1], Hex::new(1, 0)).unwrap();
        battle
    }

    #[test]
    fn a_battle_starts_with_the_placement() {
        let battle = battle(&[(0, 0)], &[(0, 2)], 1);

        assert_eq!(BattlePhase::Placement, battle.phase());
        assert_eq!(None, battle.active_turn());
        assert!(battle.upcoming_turns(8).is_empty());
    }

    #[test]
    fn turns_cannot_start_before_every_squad_unit_is_placed() {
        let mut battle = battle(&[(0, 0), (1, 0)], &[(0, 2)], 2);
        let unit = squad_ids(&battle)[0];
        battle.place(unit, Hex::new(0, 0)).unwrap();

        assert_eq!(
            Err(StartTurnsError::UnplacedSquadUnits),
            battle.start_turns()
        );
        assert_eq!(BattlePhase::Placement, battle.phase());
    }

    #[test]
    fn starting_the_turns_ends_the_placement_and_starts_the_first_turn() {
        let mut battle = placed_battle();

        let first = battle.start_turns().unwrap();

        assert_eq!(BattlePhase::Turns, battle.phase());
        assert!(first.is_some());
        assert_eq!(first, battle.active_turn());
    }

    #[test]
    fn turns_cannot_start_twice() {
        let mut battle = placed_battle();
        battle.start_turns().unwrap();

        assert_eq!(Err(StartTurnsError::AlreadyStarted), battle.start_turns());
    }

    #[test]
    fn units_cannot_be_placed_or_removed_once_the_turns_started() {
        let mut battle = battle(&[(0, 0), (1, 0)], &[(0, 2)], 1);
        let unit = squad_ids(&battle)[0];
        battle.place(unit, Hex::new(0, 0)).unwrap();
        battle.start_turns().unwrap();

        assert_eq!(Err(PlacementError::PlacementOver), battle.remove(unit));
        assert_eq!(
            Err(PlacementError::PlacementOver),
            battle.place(unit, Hex::new(1, 0))
        );
        assert_eq!(Some(Hex::new(0, 0)), battle.position(unit));
    }

    #[test]
    fn every_unit_starts_the_turns_at_the_threshold_plus_its_speed() {
        let mut battle = placed_battle();
        battle.start_turns().unwrap();

        for (id, unit) in battle.units() {
            assert_eq!(
                Some(TURN_THRESHOLD + unit.unit.stats.speed),
                battle.charge_time(id)
            );
        }
    }

    #[test]
    fn every_unit_is_in_the_turn_order() {
        let mut battle = placed_battle();
        battle.start_turns().unwrap();

        let upcoming = battle.upcoming_turns(100);

        for (id, _) in battle.units() {
            assert!(upcoming.contains(&id), "{id:?}");
        }
    }

    #[test]
    fn equally_fast_squad_units_take_turns_in_placement_order() {
        let unit = squad(1).remove(0);
        let map = map(vec![spawn_tiles(&[(0, 0), (1, 0)], &[(0, 2)])]);
        let mut battle = Battle::start(
            &map,
            &[unit.clone(), unit],
            BUDGET,
            enemies().as_enemy_definitions(),
            &mut FixedRandom::new([0, 0, 0, 0]),
        )
        .unwrap();
        let units = squad_ids(&battle);
        battle.place(units[1], Hex::new(0, 0)).unwrap();
        battle.place(units[0], Hex::new(1, 0)).unwrap();

        battle.start_turns().unwrap();

        assert_eq!(vec![units[1], units[0]], battle.upcoming_turns(2));
    }

    #[test]
    fn upcoming_turns_do_not_change_the_battle_and_match_the_turns_then_taken() {
        let mut battle = placed_battle();
        battle.start_turns().unwrap();
        let upcoming = battle.upcoming_turns(8);
        let taken: Vec<BattleUnitId> = (0..8)
            .map(|_| {
                let unit = battle.active_turn().unwrap().unit;
                battle.end_turn(unit).unwrap();
                unit
            })
            .collect();

        assert_eq!(upcoming, taken);
    }

    #[test]
    fn computing_upcoming_turns_leaves_the_battle_as_it_was() {
        let mut battle = placed_battle();
        battle.start_turns().unwrap();
        let before_charge_times: Vec<Option<u32>> = battle
            .units()
            .map(|(id, _)| battle.charge_time(id))
            .collect();
        let before_turn = battle.active_turn();

        let _ = battle.upcoming_turns(8);

        let after_charge_times: Vec<Option<u32>> = battle
            .units()
            .map(|(id, _)| battle.charge_time(id))
            .collect();
        assert_eq!(before_charge_times, after_charge_times);
        assert_eq!(before_turn, battle.active_turn());
    }

    #[test]
    fn ending_the_active_units_turn_passes_the_turn_on() {
        let mut battle = placed_battle();
        let first = battle.start_turns().unwrap().unwrap();
        let expected_next = battle.upcoming_turns(2)[1];
        let charge_time = battle.charge_time(first.unit).unwrap();

        let next = battle.end_turn(first.unit).unwrap().next;

        assert_eq!(
            Some(Turn {
                unit: expected_next,
                action_points: ACTION_POINTS_PER_TURN,
                movement_left: 0
            }),
            next
        );
        assert_eq!(
            Some(charge_time - 100 + 10 * ACTION_POINTS_PER_TURN),
            battle.charge_time(first.unit)
        );
    }

    #[test]
    fn ending_a_turn_while_placing_fails() {
        let mut battle = placed_battle();
        let unit = squad_ids(&battle)[0];

        assert_eq!(Err(TurnError::TurnsNotStarted), battle.end_turn(unit));
    }

    #[test]
    fn ending_the_turn_of_a_unit_that_is_not_active_fails() {
        let mut battle = placed_battle();
        let active = battle.start_turns().unwrap().unwrap().unit;
        let other = battle
            .units()
            .map(|(id, _)| id)
            .find(|id| *id != active)
            .unwrap();

        assert_eq!(
            Err(TurnError::NotTheActiveUnit(active)),
            battle.end_turn(other)
        );
        assert_eq!(active, battle.active_turn().unwrap().unit);
    }

    /// A battle whose turns started, with one enemy on the first enemy position and the squad units
    /// placed on the player positions in order, on `map`. Every unit has a movement of 3 and a jump of 1.
    /// The first squad unit is the fastest and takes the first turn; it is returned along with the battle.
    pub(super) fn moving_battle(
        map: &mut GameMap,
        player: &[(i32, i32)],
        enemy: &[(i32, i32)],
    ) -> (Battle, BattleUnitId) {
        map.spawn_positions = vec![spawn_tiles(player, enemy)];
        let mut battle = start(map, player.len(), &mut FixedRandom::new([0, 0, 0, 0]));
        for unit in &mut battle.units {
            unit.unit.stats.movement = 3;
            unit.unit.stats.jump = 1;
            unit.unit.stats.speed = 1;
        }
        let units = squad_ids(&battle);
        battle.units[units[0].0].unit.stats.speed = 50;
        for (unit, hex) in units.iter().zip(hexes(player)) {
            battle.place(*unit, hex).unwrap();
        }
        battle.start_turns().unwrap();
        assert_eq!(units[0], battle.active_turn().unwrap().unit);
        (battle, units[0])
    }

    /// A flat map with a squad unit on (0, 0), which takes the first turn, and an enemy far away on (0, 4).
    fn single_mover() -> (Battle, GameMap, BattleUnitId) {
        let mut map = map(Vec::new());
        let (battle, unit) = moving_battle(&mut map, &[(0, 0)], &[(0, 4)]);
        (battle, map, unit)
    }

    fn turn(battle: &Battle) -> Turn {
        battle.active_turn().unwrap()
    }

    #[test]
    fn only_the_active_unit_can_move() {
        let mut map = map(Vec::new());
        let (mut battle, active) = moving_battle(&mut map, &[(0, 0), (1, 0)], &[(0, 4)]);
        let enemy = battle.unit_at(Hex::new(0, 4)).unwrap();
        let ally = squad_ids(&battle)[1];

        for other in [ally, enemy] {
            let before = battle.position(other);
            let result = battle.move_unit(&map, other, Hex::new(-1, 2));

            assert_eq!(
                Err(MoveError::NotItsTurn(TurnError::NotTheActiveUnit(active))),
                result
            );
            assert_eq!(before, battle.position(other));
            assert!(battle.reachable_tiles(&map, other).is_empty());
        }
        assert_eq!(ACTION_POINTS_PER_TURN, turn(&battle).action_points);
    }

    #[test]
    fn units_cannot_move_while_placing() {
        let map = map(vec![spawn_tiles(&[(0, 0)], &[(0, 4)])]);
        let mut battle = start(&map, 1, &mut FixedRandom::new([0, 0, 0, 0]));
        let unit = squad_ids(&battle)[0];
        battle.place(unit, Hex::new(0, 0)).unwrap();

        assert_eq!(
            Err(MoveError::NotItsTurn(TurnError::TurnsNotStarted)),
            battle.move_unit(&map, unit, Hex::new(1, 0))
        );
        assert_eq!(Some(Hex::new(0, 0)), battle.position(unit));
    }

    #[test]
    fn moving_moves_the_unit_along_the_path_and_reports_the_action_points_spent() {
        let (mut battle, map, unit) = single_mover();

        let unit_move = battle.move_unit(&map, unit, Hex::new(2, 0)).unwrap();

        assert_eq!(
            vec![Hex::new(0, 0), Hex::new(1, 0), Hex::new(2, 0)],
            unit_move.path
        );
        assert_eq!(MOVEMENT_COST, unit_move.action_points);
        assert_eq!(Some(Hex::new(2, 0)), battle.position(unit));
        assert_eq!(Some(unit), battle.unit_at(Hex::new(2, 0)));
        assert_eq!(None, battle.unit_at(Hex::new(0, 0)));
    }

    #[test]
    fn moving_spends_2_action_points_for_a_budget_of_movement_steps_spread_over_several_moves() {
        let (mut battle, map, unit) = single_mover();

        let first = battle.move_unit(&map, unit, Hex::new(1, 0)).unwrap();
        assert_eq!(2, first.action_points);
        assert_eq!(ACTION_POINTS_PER_TURN - 2, turn(&battle).action_points);
        assert_eq!(2, turn(&battle).movement_left);

        let second = battle.move_unit(&map, unit, Hex::new(3, 0)).unwrap();
        assert_eq!(0, second.action_points);
        assert_eq!(ACTION_POINTS_PER_TURN - 2, turn(&battle).action_points);
        assert_eq!(0, turn(&battle).movement_left);
    }

    #[test]
    fn a_move_longer_than_the_budget_spends_further_action_points() {
        let (mut battle, map, unit) = single_mover();
        battle.move_unit(&map, unit, Hex::new(1, 0)).unwrap();

        // Two steps are left, the move takes four: two more steps are bought.
        let unit_move = battle.move_unit(&map, unit, Hex::new(1, 4)).unwrap();

        assert_eq!(4, unit_move.path.len() - 1);
        assert_eq!(2, unit_move.action_points);
        assert_eq!(0, turn(&battle).action_points);
        assert_eq!(1, turn(&battle).movement_left);
    }

    #[test]
    fn a_move_needing_more_action_points_than_left_fails_and_changes_nothing() {
        let mut map = map(Vec::new());
        let (mut battle, unit) = moving_battle(&mut map, &[(-3, 0)], &[(0, 4)]);
        let before = turn(&battle);

        // 4 AP buy two times three steps, the move takes seven.
        let result = battle.move_unit(&map, unit, Hex::new(4, 0));

        assert_eq!(Err(MoveError::NotEnoughActionPoints), result);
        assert_eq!(Some(Hex::new(-3, 0)), battle.position(unit));
        assert_eq!(before, turn(&battle));
        assert!(battle.move_unit(&map, unit, Hex::new(3, 0)).is_ok());
    }

    #[test]
    fn the_movement_budget_expires_at_the_end_of_the_turn() {
        let (mut battle, map, unit) = single_mover();
        battle.move_unit(&map, unit, Hex::new(1, 0)).unwrap();
        assert_eq!(2, turn(&battle).movement_left);

        battle.end_turn(unit).unwrap();
        while turn(&battle).unit != unit {
            let other = turn(&battle).unit;
            battle.end_turn(other).unwrap();
        }

        assert_eq!(0, turn(&battle).movement_left);
        assert_eq!(ACTION_POINTS_PER_TURN, turn(&battle).action_points);
    }

    #[test]
    fn moving_to_the_units_own_tile_or_off_the_map_fails() {
        let (mut battle, map, unit) = single_mover();

        for target in [Hex::new(0, 0), Hex::new(9, 0)] {
            assert_eq!(
                Err(MoveError::Unreachable),
                battle.move_unit(&map, unit, target),
                "{target:?}"
            );
        }
        assert_eq!(ACTION_POINTS_PER_TURN, turn(&battle).action_points);
    }

    #[test]
    fn paths_pass_through_allies() {
        let mut map = map(Vec::new());
        let (battle, unit) = moving_battle(&mut map, &[(0, 0), (1, 0)], &[(0, 4)]);

        let unit_move = battle.plan_move(&map, unit, Hex::new(2, 0)).unwrap();

        assert_eq!(
            vec![Hex::new(0, 0), Hex::new(1, 0), Hex::new(2, 0)],
            unit_move.path
        );
    }

    #[test]
    fn paths_do_not_pass_through_enemies() {
        let mut map = map(Vec::new());
        let (battle, unit) = moving_battle(&mut map, &[(0, 0)], &[(1, 0)]);

        let unit_move = battle.plan_move(&map, unit, Hex::new(2, 0)).unwrap();

        // Around the enemy takes one step more.
        assert_eq!(4, unit_move.path.len());
        assert!(!unit_move.path.contains(&Hex::new(1, 0)));
    }

    #[test]
    fn paths_never_end_on_an_occupied_tile() {
        let mut map = map(Vec::new());
        let (battle, unit) = moving_battle(&mut map, &[(0, 0), (1, 0)], &[(0, 1)]);

        for occupied in [Hex::new(1, 0), Hex::new(0, 1)] {
            assert_eq!(
                Err(MoveError::Unreachable),
                battle.plan_move(&map, unit, occupied),
                "{occupied:?}"
            );
            let reachable = battle.reachable_tiles(&map, unit);
            assert!(reachable.iter().all(|tile| tile.hex != occupied));
        }
    }

    /// A flat map of height 1 with the tile at (1, 0) at `height`.
    fn map_with_tile_at_height(height: u8) -> GameMap {
        let mut map = map(Vec::new());
        map.get_tile_mut_unchecked(Hex::new(1, 0)).height = height;
        map
    }

    #[test]
    fn climbing_higher_than_jump_is_blocked() {
        // The units jump 1.
        for (height, reachable) in [(2, true), (3, false)] {
            let mut map = map_with_tile_at_height(height);
            let (battle, unit) = moving_battle(&mut map, &[(0, 0)], &[(0, 4)]);

            let result = battle.plan_move(&map, unit, Hex::new(1, 0));

            assert_eq!(reachable, result.is_ok(), "height {height}");
        }
    }

    #[test]
    fn dropping_lower_than_jump_is_blocked() {
        // The units jump 1.
        for (height, reachable) in [(2, true), (3, false)] {
            let mut map = map_with_tile_at_height(height);
            let (battle, unit) = moving_battle(&mut map, &[(1, 0)], &[(0, 4)]);

            let result = battle.plan_move(&map, unit, Hex::new(2, 0));

            assert_eq!(reachable, result.is_ok(), "height {height}");
        }
    }

    #[test]
    fn reachable_tiles_cost_what_moving_there_costs() {
        let (mut battle, map, unit) = single_mover();
        battle.move_unit(&map, unit, Hex::new(1, 0)).unwrap();

        let reachable = battle.reachable_tiles(&map, unit);

        // Two steps are left, then 2 AP buy three more.
        let farthest = reachable
            .iter()
            .map(|tile| Hex::new(1, 0).unsigned_distance_to(tile.hex))
            .max();
        assert_eq!(Some(5), farthest);
        for tile in &reachable {
            let planned = battle.plan_move(&map, unit, tile.hex).unwrap();
            assert_eq!(planned.action_points, tile.action_points, "{:?}", tile.hex);
        }
        assert!(reachable.contains(&ReachableTile {
            hex: Hex::new(3, 0),
            action_points: 0
        }));
        assert!(reachable.contains(&ReachableTile {
            hex: Hex::new(4, 0),
            action_points: 2
        }));
    }

    /// No status effects, for skills applying none.
    static NO_STATUS_EFFECTS: LazyLock<Definitions<StatusEffect>> =
        LazyLock::new(Definitions::default);

    /// What using `skills` needs, if none of them applies a status effect.
    pub(super) fn without_status_effects(skills: &Definitions<Skill>) -> SkillDefinitions<'_> {
        SkillDefinitions {
            skills,
            status_effects: &NO_STATUS_EFFECTS,
        }
    }

    pub(super) const MELEE: Id<Skill> = Id::from_name("Melee Attack");
    const RANGED: Id<Skill> = Id::from_name("Ranged Attack");
    /// Hits allies only.
    const ALLY_BONK: Id<Skill> = Id::from_name("Ally Bonk");
    /// Hits the caster only.
    const SELF_BONK: Id<Skill> = Id::from_name("Self Bonk");

    pub(super) fn skill(
        name: &str,
        range: (u8, u8),
        targets: (bool, bool, bool),
    ) -> (Id<Skill>, Skill) {
        let (can_target_enemies, can_target_allies, can_target_self) = targets;
        (
            Id::from_name(name),
            Skill {
                name: name.to_string(),
                description: String::new(),
                ap_cost: 2,
                min_range: range.0,
                max_range: range.1,
                can_target_enemies,
                can_target_allies,
                can_target_self,
                target_shape: TargetShape::Tile,
                effects: vec![SkillEffect::Damage { percent: 100 }],
            },
        )
    }

    /// Melee and ranged attacks on enemies, and bonks on allies or the caster, each for 2 AP.
    pub(super) fn skills() -> Definitions<Skill> {
        Definitions::from_iter([
            skill("Melee Attack", (1, 1), (true, false, false)),
            skill("Ranged Attack", (2, 4), (true, false, false)),
            skill("Ally Bonk", (1, 1), (false, true, false)),
            skill("Self Bonk", (0, 0), (false, false, true)),
        ])
    }

    /// A [moving_battle] whose units know every skill of [skills], have 100 health, a base attack of 3
    /// and a strength of 2.
    pub(super) fn attack_battle(
        map: &mut GameMap,
        player: &[(i32, i32)],
        enemy: &[(i32, i32)],
    ) -> (Battle, BattleUnitId) {
        let (mut battle, unit) = moving_battle(map, player, enemy);
        for battle_unit in &mut battle.units {
            let unit = &mut battle_unit.unit;
            unit.skills = vec![MELEE, RANGED, ALLY_BONK, SELF_BONK];
            unit.stats.max_health = 100;
            unit.current_health = 100;
            unit.base_attack = 3;
            unit.stats.strength = 2;
        }
        (battle, unit)
    }

    /// Adds a further enemy with the same stats as the first one on the tile at `hex`, in the turn order.
    pub(super) fn add_enemy(battle: &mut Battle, hex: Hex) -> BattleUnitId {
        let (first_enemy, _) = battle
            .units()
            .find(|(_, unit)| unit.team == TeamId::Enemy)
            .unwrap();
        let unit = battle.units[first_enemy.0].unit.clone();
        let id = battle.add_unit(unit, TeamId::Enemy);
        battle.placements.push(super::Placement { unit: id, hex });
        let order: Vec<BattleUnitId> = battle.placed_units().map(|(unit, _)| unit).collect();
        battle.timeline = Some(super::Timeline::start(order, &battle.units));
        id
    }

    pub(super) fn health(battle: &Battle, id: BattleUnitId) -> u32 {
        battle.unit(id).unwrap().unit.current_health
    }

    #[test]
    fn a_skill_can_only_target_units_its_flags_allow() {
        let mut map = map(Vec::new());
        let (battle, unit) = attack_battle(&mut map, &[(0, 0), (1, 0)], &[(0, 1)]);
        let skills = skills();
        let (me, ally, enemy) = (Hex::new(0, 0), Hex::new(1, 0), Hex::new(0, 1));
        let target = |skill, hex| {
            battle
                .plan_skill(&map, unit, skill, &skills, hex)
                .map(|_| ())
        };

        assert_eq!(Ok(()), target(MELEE, enemy));
        assert_eq!(Err(SkillError::NotAllowedTarget), target(MELEE, ally));
        assert_eq!(Ok(()), target(ALLY_BONK, ally));
        assert_eq!(Err(SkillError::NotAllowedTarget), target(ALLY_BONK, enemy));
        assert_eq!(Ok(()), target(SELF_BONK, me));
        assert_eq!(
            vec![enemy],
            battle.skill_targets(&map, unit, MELEE, &skills)
        );
        assert_eq!(
            vec![ally],
            battle.skill_targets(&map, unit, ALLY_BONK, &skills)
        );
        assert_eq!(
            vec![me],
            battle.skill_targets(&map, unit, SELF_BONK, &skills)
        );
    }

    #[test]
    fn allies_do_not_cover_the_caster_and_empty_tiles_cannot_be_targeted() {
        let mut map = map(Vec::new());
        let (mut battle, unit) = attack_battle(&mut map, &[(0, 0)], &[(0, 3)]);
        let near_bonk = Id::from_name("Near Ally Bonk");
        let mut skills = skills();
        skills.insert(
            near_bonk,
            skill("Near Ally Bonk", (0, 1), (false, true, false)).1,
        );
        battle.units[unit.0].unit.skills.push(near_bonk);

        assert_eq!(
            Err(SkillError::NotAllowedTarget),
            battle.plan_skill(&map, unit, near_bonk, &skills, Hex::new(0, 0))
        );
        assert_eq!(
            Err(SkillError::NoTarget),
            battle.plan_skill(&map, unit, RANGED, &skills, Hex::new(2, 0))
        );
    }

    #[test]
    fn a_skill_can_only_target_units_within_its_range() {
        let mut map = map(Vec::new());
        let (mut battle, unit) = attack_battle(&mut map, &[(0, 0)], &[(0, 1)]);
        let skills = skills();
        let enemy = battle.unit_at(Hex::new(0, 1)).unwrap();

        for (hex, melee, ranged) in [
            (Hex::new(0, 1), Ok(()), Err(SkillError::OutOfRange)),
            (Hex::new(0, 2), Err(SkillError::OutOfRange), Ok(())),
            (Hex::new(0, 4), Err(SkillError::OutOfRange), Ok(())),
            (
                Hex::new(0, 5),
                Err(SkillError::OutOfRange),
                Err(SkillError::OutOfRange),
            ),
        ] {
            battle.placements[0] = super::Placement { unit: enemy, hex };
            let target = |skill| {
                battle
                    .plan_skill(&map, unit, skill, &skills, hex)
                    .map(|_| ())
            };
            assert_eq!(melee, target(MELEE), "{hex:?}");
            assert_eq!(ranged, target(RANGED), "{hex:?}");
        }
    }

    #[test]
    fn the_skill_range_holds_every_map_tile_within_the_minimum_and_maximum_distance() {
        let mut map = map(Vec::new());
        let (battle, unit) = attack_battle(&mut map, &[(0, 0)], &[(0, 1)]);
        let skills = skills();

        let range = battle.skill_range(&map, unit, RANGED, &skills);

        // Rings of distance 2, 3 and 4 hold 6 tiles per step of distance.
        assert_eq!(6 * (2 + 3 + 4), range.len());
        assert!(range.iter().all(|hex| {
            let distance = Hex::ZERO.unsigned_distance_to(*hex);
            (2..=4).contains(&distance)
        }));
        // Near the edge, the range ends with the map.
        let (battle, unit) = attack_battle(&mut map, &[(0, 4)], &[(0, 1)]);
        let range = battle.skill_range(&map, unit, RANGED, &skills);
        assert!(range.iter().all(|hex| map.get_tile(*hex).is_some()));
    }

    #[test]
    fn dead_units_cannot_be_targeted() {
        let mut map = map(Vec::new());
        // A second enemy keeps the battle going.
        let (mut battle, unit) = attack_battle(&mut map, &[(0, 0)], &[(0, 1)]);
        add_enemy(&mut battle, Hex::new(0, 4));
        let skills = skills();
        let enemy = battle.unit_at(Hex::new(0, 1)).unwrap();
        battle.units[enemy.0].unit.current_health = 1;
        battle
            .use_skill(
                &map,
                unit,
                MELEE,
                without_status_effects(&skills),
                Hex::new(0, 1),
            )
            .unwrap();

        assert_eq!(
            Err(SkillError::NoTarget),
            battle.plan_skill(&map, unit, MELEE, &skills, Hex::new(0, 1))
        );
        assert!(battle.skill_targets(&map, unit, MELEE, &skills).is_empty());
    }

    #[test]
    fn a_unit_can_only_use_skills_it_knows() {
        let mut map = map(Vec::new());
        let (mut battle, unit) = attack_battle(&mut map, &[(0, 0)], &[(0, 1)]);
        battle.units[unit.0].unit.skills = vec![RANGED];

        assert_eq!(
            Err(SkillError::NotItsSkill),
            battle.plan_skill(&map, unit, MELEE, &skills(), Hex::new(0, 1))
        );
    }

    #[test]
    fn only_the_active_unit_can_use_skills() {
        let mut map = map(Vec::new());
        let (mut battle, active) = attack_battle(&mut map, &[(0, 0), (1, 0)], &[(0, 1)]);
        let enemy = battle.unit_at(Hex::new(0, 1)).unwrap();

        let result = battle.use_skill(
            &map,
            enemy,
            MELEE,
            without_status_effects(&skills()),
            Hex::new(0, 0),
        );

        assert_eq!(
            Err(SkillError::NotItsTurn(TurnError::NotTheActiveUnit(active))),
            result
        );
        assert_eq!(100, health(&battle, active));
    }

    #[test]
    fn skills_cannot_be_used_while_placing() {
        let map = map(vec![spawn_tiles(&[(0, 0)], &[(0, 1)])]);
        let mut battle = start(&map, 1, &mut FixedRandom::new([0, 0, 0, 0]));
        let unit = squad_ids(&battle)[0];
        battle.place(unit, Hex::new(0, 0)).unwrap();
        battle.units[unit.0].unit.skills = vec![MELEE];

        assert_eq!(
            Err(SkillError::NotItsTurn(TurnError::TurnsNotStarted)),
            battle.use_skill(
                &map,
                unit,
                MELEE,
                without_status_effects(&skills()),
                Hex::new(0, 1)
            )
        );
    }

    #[test]
    fn using_a_skill_spends_its_ap_cost_and_works_several_times_per_turn() {
        let mut map = map(Vec::new());
        let (mut battle, unit) = attack_battle(&mut map, &[(0, 0)], &[(0, 1)]);
        let skills = skills();

        let first = battle
            .use_skill(
                &map,
                unit,
                MELEE,
                without_status_effects(&skills),
                Hex::new(0, 1),
            )
            .unwrap();
        assert_eq!(2, first.action_points);
        assert_eq!(ACTION_POINTS_PER_TURN - 2, turn(&battle).action_points);

        battle
            .use_skill(
                &map,
                unit,
                MELEE,
                without_status_effects(&skills),
                Hex::new(0, 1),
            )
            .unwrap();
        assert_eq!(ACTION_POINTS_PER_TURN - 4, turn(&battle).action_points);
    }

    #[test]
    fn using_a_skill_without_enough_action_points_fails_and_changes_nothing() {
        let mut map = map(Vec::new());
        let (mut battle, unit) = attack_battle(&mut map, &[(0, 0)], &[(0, 1)]);
        let enemy = battle.unit_at(Hex::new(0, 1)).unwrap();
        battle
            .timeline
            .as_mut()
            .unwrap()
            .active_turn_mut(unit)
            .unwrap()
            .action_points = 1;

        let result = battle.use_skill(
            &map,
            unit,
            MELEE,
            without_status_effects(&skills()),
            Hex::new(0, 1),
        );

        assert_eq!(Err(SkillError::NotEnoughActionPoints), result);
        assert_eq!(1, turn(&battle).action_points);
        assert_eq!(100, health(&battle, enemy));
    }

    #[test]
    fn a_skill_deals_base_attack_plus_strength_and_reports_the_hit() {
        let mut map = map(Vec::new());
        let (mut battle, unit) = attack_battle(&mut map, &[(0, 0)], &[(0, 3)]);
        let enemy = battle.unit_at(Hex::new(0, 3)).unwrap();

        let skill_use = battle
            .use_skill(
                &map,
                unit,
                RANGED,
                without_status_effects(&skills()),
                Hex::new(0, 3),
            )
            .unwrap();

        assert_eq!(RANGED, skill_use.skill);
        assert_eq!(Hex::new(0, 3), skill_use.target);
        assert_eq!(
            vec![SkillHit {
                unit: enemy,
                damage: 3 + 2,
                died: false
            }],
            skill_use.hits
        );
        assert_eq!(100 - 5, health(&battle, enemy));
    }

    #[test]
    fn a_unit_at_0_health_dies_leaves_the_turn_order_and_stays_as_a_corpse() {
        let mut map = map(Vec::new());
        // A second enemy keeps the battle going.
        let (mut battle, unit) = attack_battle(&mut map, &[(0, 0)], &[(0, 1)]);
        add_enemy(&mut battle, Hex::new(0, 4));
        let enemy = battle.unit_at(Hex::new(0, 1)).unwrap();
        battle.units[enemy.0].unit.current_health = 4;

        let skill_use = battle
            .use_skill(
                &map,
                unit,
                MELEE,
                without_status_effects(&skills()),
                Hex::new(0, 1),
            )
            .unwrap();

        // The damage dealt is not capped at the health the unit had.
        assert_eq!(
            vec![SkillHit {
                unit: enemy,
                damage: 5,
                died: true
            }],
            skill_use.hits
        );
        assert_eq!(0, health(&battle, enemy));
        assert!(!battle.is_alive(enemy));
        assert_eq!(None, battle.charge_time(enemy));
        assert!(!battle.upcoming_turns(20).contains(&enemy));
        assert_eq!(Some(Hex::new(0, 1)), battle.position(enemy));
        assert_eq!(Some(enemy), battle.unit_at(Hex::new(0, 1)));
        // The caster's turn goes on.
        assert_eq!(unit, turn(&battle).unit);
    }

    #[test]
    fn a_unit_killing_itself_passes_the_turn_on() {
        let mut map = map(Vec::new());
        // An ally keeps the battle going.
        let (mut battle, unit) = attack_battle(&mut map, &[(0, 0), (1, 0)], &[(0, 3)]);
        battle.units[unit.0].unit.current_health = 1;

        battle
            .use_skill(
                &map,
                unit,
                SELF_BONK,
                without_status_effects(&skills()),
                Hex::new(0, 0),
            )
            .unwrap();

        assert!(!battle.is_alive(unit));
        assert_ne!(unit, turn(&battle).unit);
        assert!(!battle.upcoming_turns(20).contains(&unit));
    }

    /// Asserts that `unit` can walk over the corpse on the tile at (1, 0) to (2, 0), but cannot end its move
    /// on the corpse.
    fn assert_corpse_can_be_passed_but_not_ended_on(
        map: &GameMap,
        battle: &Battle,
        unit: BattleUnitId,
    ) {
        let corpse = Hex::new(1, 0);
        let unit_move = battle.plan_move(map, unit, Hex::new(2, 0)).unwrap();
        assert!(unit_move.path.contains(&corpse));
        assert_eq!(
            Err(MoveError::Unreachable),
            battle.plan_move(map, unit, corpse)
        );
        let reachable = battle.reachable_tiles(map, unit);
        assert!(reachable.iter().all(|tile| tile.hex != corpse));
        assert!(reachable.iter().any(|tile| tile.hex == Hex::new(2, 0)));
    }

    #[test]
    fn corpses_of_allies_can_be_passed_but_not_ended_on() {
        let mut map = map(Vec::new());
        let (mut battle, unit) = attack_battle(&mut map, &[(0, 0), (1, 0)], &[(0, 4)]);
        let ally = squad_ids(&battle)[1];
        battle.units[ally.0].unit.current_health = 1;
        battle
            .use_skill(
                &map,
                unit,
                ALLY_BONK,
                without_status_effects(&skills()),
                Hex::new(1, 0),
            )
            .unwrap();
        assert!(!battle.is_alive(ally));

        assert_corpse_can_be_passed_but_not_ended_on(&map, &battle, unit);
    }

    #[test]
    fn corpses_of_enemies_can_be_passed_but_not_ended_on() {
        let mut map = map(Vec::new());
        let (mut battle, unit) = attack_battle(&mut map, &[(0, 0)], &[(1, 0)]);
        let enemy = battle.unit_at(Hex::new(1, 0)).unwrap();
        // A second enemy far away keeps the battle going.
        add_enemy(&mut battle, Hex::new(0, 4));
        // Alive, the enemy blocks the way.
        let unit_move = battle.plan_move(&map, unit, Hex::new(2, 0)).unwrap();
        assert!(!unit_move.path.contains(&Hex::new(1, 0)));

        battle.units[enemy.0].unit.current_health = 1;
        battle
            .use_skill(
                &map,
                unit,
                MELEE,
                without_status_effects(&skills()),
                Hex::new(1, 0),
            )
            .unwrap();
        assert!(!battle.is_alive(enemy));
        assert_eq!(None, battle.outcome());

        assert_corpse_can_be_passed_but_not_ended_on(&map, &battle, unit);
    }

    /// Hits enemies in a circle of radius 1, with a falloff of 33.
    const ENEMY_BLAST: Id<Skill> = Id::from_name("Enemy Blast");
    /// [ENEMY_BLAST], also hitting allies.
    const ALLY_BLAST: Id<Skill> = Id::from_name("Ally Blast");
    /// [ENEMY_BLAST], also hitting the caster.
    const SELF_BLAST: Id<Skill> = Id::from_name("Self Blast");

    /// [skills], and blasts in a circle of radius 1 with a falloff of 33 and a range of 0 to 4.
    fn blast_skills() -> Definitions<Skill> {
        let mut skills = skills();
        for (name, targets) in [
            ("Enemy Blast", (true, false, false)),
            ("Ally Blast", (true, true, false)),
            ("Self Blast", (true, false, true)),
        ] {
            let (id, mut blast) = skill(name, (0, 4), targets);
            blast.target_shape = TargetShape::Circle {
                radius: 1,
                falloff_percent: 33,
            };
            skills.insert(id, blast);
        }
        skills
    }

    /// The center of the blasts in [blast_battle].
    const BLAST_CENTER: Hex = Hex::new(2, 0);

    /// An [attack_battle] whose active unit knows the blasts of [blast_skills], with units around
    /// [BLAST_CENTER]: the active unit on (1, 0) and an ally on (3, 0), one step away, enemies on the center
    /// and on (2, 1), one step away, and an ally out of reach on (4, 0).
    ///
    /// Returns the battle, the active unit, the ally next to the center, the enemy on the center, the
    /// enemy next to it and the ally out of reach.
    fn blast_battle(map: &mut GameMap) -> (Battle, [BattleUnitId; 5]) {
        let (mut battle, caster) = attack_battle(map, &[(1, 0), (3, 0), (2, 0), (4, 0)], &[(2, 1)]);
        battle.units[caster.0]
            .unit
            .skills
            .extend([ENEMY_BLAST, ALLY_BLAST, SELF_BLAST]);
        let at = |hex| battle.unit_at(hex).unwrap();
        let units = [
            caster,
            at(Hex::new(3, 0)),
            at(BLAST_CENTER),
            at(Hex::new(2, 1)),
            at(Hex::new(4, 0)),
        ];
        battle.units[units[2].0].team = TeamId::Enemy;
        (battle, units)
    }

    fn hit_units(hits: &[SkillHit]) -> Vec<BattleUnitId> {
        hits.iter().map(|hit| hit.unit).collect()
    }

    #[test]
    fn a_circle_skill_can_target_any_tile_in_range_including_empty_ones() {
        let mut map = map(Vec::new());
        let (battle, [caster, ..]) = blast_battle(&mut map);
        let skills = blast_skills();
        let empty = Hex::new(-2, 0);

        let skill_use = battle
            .plan_skill(&map, caster, ENEMY_BLAST, &skills, empty)
            .unwrap();

        assert!(skill_use.hits.is_empty());
        assert_eq!(
            Err(SkillError::OutOfRange),
            battle
                .plan_skill(&map, caster, ENEMY_BLAST, &skills, Hex::new(-4, 0))
                .map(|_| ())
        );
        assert_eq!(
            battle.skill_range(&map, caster, ENEMY_BLAST, &skills),
            battle.skill_targets(&map, caster, ENEMY_BLAST, &skills)
        );
    }

    #[test]
    fn a_circle_skill_covers_the_map_tiles_within_its_radius_of_the_target() {
        let mut map = map(Vec::new());
        let (battle, [caster, ..]) = blast_battle(&mut map);
        let skills = blast_skills();

        let skill_use = battle
            .plan_skill(&map, caster, ENEMY_BLAST, &skills, BLAST_CENTER)
            .unwrap();
        assert_eq!(BLAST_CENTER, skill_use.area[0]);
        assert_eq!(7, skill_use.area.len());

        // On the map's edge, the area ends with the map.
        let edge = Hex::new(5, 0);
        let skill_use = battle
            .plan_skill(&map, caster, ENEMY_BLAST, &skills, edge)
            .unwrap();
        assert_eq!(4, skill_use.area.len());
        assert!(
            skill_use
                .area
                .iter()
                .all(|hex| map.get_tile(*hex).is_some())
        );
    }

    #[test]
    fn a_circle_skill_hits_every_enemy_in_its_area() {
        let mut map = map(Vec::new());
        let (battle, [caster, _, center, next, _]) = blast_battle(&mut map);

        let skill_use = battle
            .plan_skill(&map, caster, ENEMY_BLAST, &blast_skills(), BLAST_CENTER)
            .unwrap();

        assert_eq!(vec![center, next], hit_units(&skill_use.hits));
    }

    #[test]
    fn a_circle_skill_hits_allies_only_with_can_target_allies() {
        let mut map = map(Vec::new());
        let (battle, [caster, ally, center, next, _]) = blast_battle(&mut map);

        let skill_use = battle
            .plan_skill(&map, caster, ALLY_BLAST, &blast_skills(), BLAST_CENTER)
            .unwrap();

        // The caster is not covered by `can_target_allies`, and the ally out of reach is not hit.
        assert_eq!(vec![center, next, ally], hit_units(&skill_use.hits));
    }

    #[test]
    fn a_circle_skill_hits_the_caster_only_with_can_target_self() {
        let mut map = map(Vec::new());
        let (battle, [caster, _, center, next, _]) = blast_battle(&mut map);

        let skill_use = battle
            .plan_skill(&map, caster, SELF_BLAST, &blast_skills(), BLAST_CENTER)
            .unwrap();

        assert_eq!(vec![center, caster, next], hit_units(&skill_use.hits));
    }

    #[test]
    fn a_circle_skill_deals_less_damage_per_step_from_the_center_and_reports_every_hit() {
        let mut map = map(Vec::new());
        let (mut battle, [caster, ally, center, next, _]) = blast_battle(&mut map);
        battle.units[next.0].unit.current_health = 4;

        let skill_use = battle
            .use_skill(
                &map,
                caster,
                ALLY_BLAST,
                without_status_effects(&blast_skills()),
                BLAST_CENTER,
            )
            .unwrap();

        // Base attack 3 + strength 2 = 5 in the center, 67 % of 5 = 3.35 one step away, rounded up.
        assert_eq!(
            vec![
                SkillHit {
                    unit: center,
                    damage: 5,
                    died: false
                },
                SkillHit {
                    unit: next,
                    damage: 4,
                    died: true
                },
                SkillHit {
                    unit: ally,
                    damage: 4,
                    died: false
                },
            ],
            skill_use.hits
        );
        assert_eq!(100 - 5, health(&battle, center));
        assert_eq!(0, health(&battle, next));
        assert!(!battle.is_alive(next));
        assert_eq!(100 - 4, health(&battle, ally));
        assert_eq!(100, health(&battle, caster));
        assert_eq!(ACTION_POINTS_PER_TURN - 2, turn(&battle).action_points);
    }

    #[test]
    fn corpses_take_no_damage() {
        let mut map = map(Vec::new());
        let (mut battle, [caster, _, center, next, _]) = blast_battle(&mut map);
        let skills = blast_skills();
        battle.units[next.0].unit.current_health = 1;
        battle
            .use_skill(
                &map,
                caster,
                ENEMY_BLAST,
                without_status_effects(&skills),
                BLAST_CENTER,
            )
            .unwrap();
        assert!(!battle.is_alive(next));

        let skill_use = battle
            .use_skill(
                &map,
                caster,
                ENEMY_BLAST,
                without_status_effects(&skills),
                BLAST_CENTER,
            )
            .unwrap();

        assert_eq!(vec![center], hit_units(&skill_use.hits));
        assert_eq!(0, health(&battle, next));
    }

    /// An [attack_battle] with the active squad unit on (0, 0) and an enemy next to it on (0, 1), both with
    /// 1 health. Returns the battle, the squad unit and the enemy.
    fn deciding_battle(
        map: &mut GameMap,
        player: &[(i32, i32)],
    ) -> (Battle, BattleUnitId, BattleUnitId) {
        let (mut battle, unit) = attack_battle(map, player, &[(0, 1)]);
        let enemy = battle.unit_at(Hex::new(0, 1)).unwrap();
        battle.units[unit.0].unit.current_health = 1;
        battle.units[enemy.0].unit.current_health = 1;
        (battle, unit, enemy)
    }

    fn melee(battle: &mut Battle, map: &GameMap, unit: BattleUnitId, target: Hex) -> SkillUse {
        battle
            .use_skill(map, unit, MELEE, without_status_effects(&skills()), target)
            .unwrap()
    }

    #[test]
    fn a_battle_is_ongoing_while_both_teams_have_living_units() {
        let mut map = map(Vec::new());
        let (mut battle, unit, _) = deciding_battle(&mut map, &[(0, 0)]);
        let second_enemy = add_enemy(&mut battle, Hex::new(0, 4));
        assert_eq!(BattlePhase::Turns, battle.phase());

        let skill_use = melee(&mut battle, &map, unit, Hex::new(0, 1));

        assert!(battle.is_alive(second_enemy));
        assert_eq!(None, skill_use.outcome);
        assert_eq!(None, battle.outcome());
        assert_eq!(BattlePhase::Turns, battle.phase());
        assert_eq!(unit, turn(&battle).unit);
    }

    #[test]
    fn killing_the_last_enemy_wins_the_battle() {
        let mut map = map(Vec::new());
        let (mut battle, unit, enemy) = deciding_battle(&mut map, &[(0, 0)]);

        let skill_use = melee(&mut battle, &map, unit, Hex::new(0, 1));

        assert!(!battle.is_alive(enemy));
        assert_eq!(Some(BattleOutcome::Victory), skill_use.outcome);
        assert_eq!(Some(BattleOutcome::Victory), battle.outcome());
        assert_eq!(BattlePhase::Ended(BattleOutcome::Victory), battle.phase());
        // The battle ends right away, in the middle of the turn.
        assert_eq!(None, battle.active_turn());
        assert!(battle.upcoming_turns(8).is_empty());
    }

    #[test]
    fn losing_the_last_own_unit_loses_the_battle() {
        let mut map = map(Vec::new());
        let (mut battle, unit, enemy) = deciding_battle(&mut map, &[(0, 0)]);
        battle.end_turn(unit).unwrap();
        assert_eq!(enemy, turn(&battle).unit);

        let skill_use = melee(&mut battle, &map, enemy, Hex::new(0, 0));

        assert!(!battle.is_alive(unit));
        assert_eq!(Some(BattleOutcome::Defeat), skill_use.outcome);
        assert_eq!(BattlePhase::Ended(BattleOutcome::Defeat), battle.phase());
        assert_eq!(None, battle.active_turn());
    }

    #[test]
    fn a_unit_killing_itself_as_the_last_of_its_team_loses_the_battle() {
        let mut map = map(Vec::new());
        let (mut battle, unit, _) = deciding_battle(&mut map, &[(0, 0)]);

        let skill_use = battle
            .use_skill(
                &map,
                unit,
                SELF_BONK,
                without_status_effects(&skills()),
                Hex::new(0, 0),
            )
            .unwrap();

        assert_eq!(Some(BattleOutcome::Defeat), skill_use.outcome);
        assert_eq!(BattlePhase::Ended(BattleOutcome::Defeat), battle.phase());
    }

    #[test]
    fn wiping_both_teams_at_once_is_a_defeat() {
        let mut map = map(Vec::new());
        let (mut battle, unit, enemy) = deciding_battle(&mut map, &[(0, 0)]);
        battle.units[unit.0].unit.skills.push(SELF_BLAST);

        let skill_use = battle
            .use_skill(
                &map,
                unit,
                SELF_BLAST,
                without_status_effects(&blast_skills()),
                Hex::new(0, 1),
            )
            .unwrap();

        assert_eq!(vec![enemy, unit], hit_units(&skill_use.hits));
        assert!(skill_use.hits.iter().all(|hit| hit.died));
        assert_eq!(Some(BattleOutcome::Defeat), skill_use.outcome);
        assert_eq!(BattlePhase::Ended(BattleOutcome::Defeat), battle.phase());
    }

    #[test]
    fn planning_a_deciding_skill_use_reports_the_outcome_without_ending_the_battle() {
        let mut map = map(Vec::new());
        let (battle, unit, _) = deciding_battle(&mut map, &[(0, 0)]);

        let planned = battle
            .plan_skill(&map, unit, MELEE, &skills(), Hex::new(0, 1))
            .unwrap();

        assert_eq!(Some(BattleOutcome::Victory), planned.outcome);
        assert_eq!(BattlePhase::Turns, battle.phase());
    }

    #[test]
    fn no_further_commands_are_accepted_once_the_battle_has_ended() {
        let mut map = map(Vec::new());
        // A second squad unit, which could still act and be placed again.
        let (mut battle, unit, _) = deciding_battle(&mut map, &[(0, 0), (1, 0)]);
        let ally = squad_ids(&battle)[1];
        melee(&mut battle, &map, unit, Hex::new(0, 1));
        assert_eq!(BattlePhase::Ended(BattleOutcome::Victory), battle.phase());
        let turn_before = battle.timeline.as_ref().unwrap().active().unwrap();

        assert_eq!(
            Err(SkillError::NotItsTurn(TurnError::BattleOver)),
            battle.use_skill(
                &map,
                unit,
                SELF_BONK,
                without_status_effects(&skills()),
                Hex::new(0, 0)
            )
        );
        assert_eq!(
            Err(MoveError::NotItsTurn(TurnError::BattleOver)),
            battle.move_unit(&map, unit, Hex::new(-1, 0))
        );
        assert!(battle.reachable_tiles(&map, unit).is_empty());
        assert_eq!(Err(TurnError::BattleOver), battle.end_turn(unit));
        assert_eq!(Err(TurnError::BattleOver), battle.end_turn(ally));
        assert_eq!(Err(PlacementError::PlacementOver), battle.remove(ally));
        assert_eq!(Err(StartTurnsError::AlreadyStarted), battle.start_turns());

        // Nothing changed.
        assert_eq!(Some(Hex::new(0, 0)), battle.position(unit));
        assert_eq!(Some(Hex::new(1, 0)), battle.position(ally));
        assert_eq!(1, health(&battle, unit));
        assert_eq!(
            turn_before,
            battle.timeline.as_ref().unwrap().active().unwrap()
        );
        assert_eq!(BattlePhase::Ended(BattleOutcome::Victory), battle.phase());
    }
}
