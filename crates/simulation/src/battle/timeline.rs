//! Who acts when: a timeline of charge times, based on unit speed.
//!
//! Every unit has a charge time. Each tick, every unit adds its speed to it. A unit whose charge time
//! is at [TURN_THRESHOLD] or above can act, the one with the highest charge time first, so faster
//! units act more often. Ending a turn costs charge time, and unspent action points give some back.

use super::{BattleUnit, BattleUnitId};
use crate::TeamId;
use std::cmp::Reverse;
use std::fmt::{Display, Formatter};

/// The charge time a unit needs to act.
pub const TURN_THRESHOLD: u32 = 100;

/// The action points every unit starts its turn with. Unspent ones do not carry over. A placeholder.
pub const ACTION_POINTS_PER_TURN: u32 = 4;

/// The charge time a unit loses by ending its turn. A placeholder.
pub const END_TURN_COST: u32 = 100;

/// The charge time a unit gets back for every action point it did not spend in its turn. A placeholder.
pub const CHARGE_PER_UNSPENT_ACTION_POINT: u32 = 10;

/// The turn of the unit that acts now.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Turn {
    pub unit: BattleUnitId,
    /// What the unit has left to spend in this turn.
    pub action_points: u32,
    /// The steps the unit can still move in this turn without spending action points. Starts at 0, see
    /// [MOVEMENT_COST](super::MOVEMENT_COST).
    pub movement_left: u32,
}

impl Turn {
    /// The start of a turn: [ACTION_POINTS_PER_TURN] and no movement left.
    fn start(unit: BattleUnitId) -> Self {
        Self {
            unit,
            action_points: ACTION_POINTS_PER_TURN,
            movement_left: 0,
        }
    }

    /// Spends `action_points`. Nothing changes if the unit has fewer left.
    pub(super) fn spend_action_points(
        &mut self,
        action_points: u32,
    ) -> Result<(), NotEnoughActionPoints> {
        self.action_points = self
            .action_points
            .checked_sub(action_points)
            .ok_or(NotEnoughActionPoints)?;
        Ok(())
    }
}

/// An action costs more action points than the unit has left.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct NotEnoughActionPoints;

/// A unit's charge time.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Charge {
    unit: BattleUnitId,
    charge_time: u32,
}

/// The charge times of every unit taking turns, and whose turn it is.
///
/// Speeds and teams are looked up in the battle's units whenever they are needed, so changes to a
/// unit's speed count right away.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct Timeline {
    /// In placement order, which breaks the last tie.
    charges: Vec<Charge>,
    /// `None` only if no unit can act anymore: none has enough charge time and none has any speed.
    active: Option<Turn>,
}

impl Timeline {
    /// Starts the timeline with every unit of `placement_order` at [TURN_THRESHOLD] plus its speed,
    /// and gives the first turn to the unit that acts first.
    pub(super) fn start(
        placement_order: impl IntoIterator<Item = BattleUnitId>,
        units: &[BattleUnit],
    ) -> Self {
        let charges = placement_order
            .into_iter()
            .map(|unit| Charge {
                unit,
                charge_time: TURN_THRESHOLD + speed(units, unit),
            })
            .collect();

        let mut timeline = Self {
            charges,
            active: None,
        };
        timeline.active = timeline.next_turn(units);
        timeline
    }

    pub(super) fn active(&self) -> Option<Turn> {
        self.active
    }

    /// The active turn, to spend its action points. Fails if it is not `unit`'s turn.
    pub(super) fn active_turn_mut(&mut self, unit: BattleUnitId) -> Result<&mut Turn, TurnError> {
        let active = self.active.as_mut().ok_or(TurnError::NoActiveUnit)?;
        if active.unit != unit {
            return Err(TurnError::NotTheActiveUnit(active.unit));
        }
        Ok(active)
    }

    pub(super) fn charge_time(&self, unit: BattleUnitId) -> Option<u32> {
        self.charges
            .iter()
            .find(|charge| charge.unit == unit)
            .map(|charge| charge.charge_time)
    }

    /// Ends the active unit's turn: it loses [END_TURN_COST] charge time and gets
    /// [CHARGE_PER_UNSPENT_ACTION_POINT] back for every unspent action point.
    /// Then the next unit's turn starts, which is returned.
    ///
    /// Nothing changes if `unit` is not the active unit.
    pub(super) fn end_turn(
        &mut self,
        unit: BattleUnitId,
        units: &[BattleUnit],
    ) -> Result<Option<Turn>, TurnError> {
        let active = *self.active_turn_mut(unit)?;

        if let Some(charge) = self.charges.iter_mut().find(|charge| charge.unit == unit) {
            charge.charge_time = charge.charge_time.saturating_sub(END_TURN_COST)
                + active.action_points * CHARGE_PER_UNSPENT_ACTION_POINT;
        }

        self.active = self.next_turn(units);
        Ok(self.active)
    }

    /// Takes `unit` out of the turn order, as it died. If it was the active unit, the next unit's turn starts.
    pub(super) fn remove(&mut self, unit: BattleUnitId, units: &[BattleUnit]) {
        self.charges.retain(|charge| charge.unit != unit);
        if self.active.is_some_and(|active| active.unit == unit) {
            self.active = self.next_turn(units);
        }
    }

    /// The units whose turns come next, starting with the active unit, if every unit ended its turn
    /// with the action points it has now: the active unit with what it has left, everyone else with
    /// all of theirs. Fewer than `count` only if no unit can act anymore after them.
    ///
    /// Status effects run out as they would at the end of each of those turns, so a speed change ending
    /// counts, too.
    pub(super) fn upcoming(&self, count: usize, units: &[BattleUnit]) -> Vec<BattleUnitId> {
        let mut timeline = self.clone();
        let mut units = units.to_vec();
        let mut turns = Vec::with_capacity(count);
        while turns.len() < count
            && let Some(active) = timeline.active
        {
            turns.push(active.unit);
            if let Some(unit) = units.get_mut(active.unit.0) {
                unit.tick_status_effects();
            }
            // Ending the active unit's turn cannot fail.
            let _ = timeline.end_turn(active.unit, &units);
        }
        turns
    }

    /// Ticks until a unit can act, then picks the unit that acts first.
    fn next_turn(&mut self, units: &[BattleUnit]) -> Option<Turn> {
        if !self.can_anyone_act() {
            let ticks = self.ticks_until_anyone_can_act(units)?;
            for charge in &mut self.charges {
                charge.charge_time += ticks * speed(units, charge.unit);
            }
        }

        self.charges
            .iter()
            .enumerate()
            .filter(|(_, charge)| charge.charge_time >= TURN_THRESHOLD)
            .max_by_key(|(placement, charge)| {
                (
                    charge.charge_time,
                    speed(units, charge.unit),
                    team(units, charge.unit) == TeamId::Player,
                    Reverse(*placement),
                )
            })
            .map(|(_, charge)| Turn::start(charge.unit))
    }

    fn can_anyone_act(&self) -> bool {
        self.charges
            .iter()
            .any(|charge| charge.charge_time >= TURN_THRESHOLD)
    }

    /// The fewest ticks after which a unit can act, or `None` if no unit has any speed.
    fn ticks_until_anyone_can_act(&self, units: &[BattleUnit]) -> Option<u32> {
        self.charges
            .iter()
            .filter_map(|charge| {
                let speed = speed(units, charge.unit);
                (speed > 0).then(|| {
                    TURN_THRESHOLD
                        .saturating_sub(charge.charge_time)
                        .div_ceil(speed)
                })
            })
            .min()
    }
}

fn speed(units: &[BattleUnit], unit: BattleUnitId) -> u32 {
    units.get(unit.0).map_or(0, |unit| unit.stats().speed)
}

fn team(units: &[BattleUnit], unit: BattleUnitId) -> TeamId {
    units.get(unit.0).map_or(TeamId::Enemy, |unit| unit.team)
}

/// Why a unit could not act or end its turn: it is not its turn.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TurnError {
    /// Units are still being placed, so nobody takes turns yet.
    TurnsNotStarted,
    /// No unit can act anymore.
    NoActiveUnit,
    /// Only the active unit can act and end its turn. This is the active one.
    NotTheActiveUnit(BattleUnitId),
    /// The battle has ended, so nobody acts anymore.
    BattleOver,
}

impl Display for TurnError {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::TurnsNotStarted => write!(f, "the turns have not started yet"),
            Self::NoActiveUnit => write!(f, "no unit can act"),
            Self::NotTheActiveUnit(active) => {
                write!(f, "it is the turn of unit {active:?}")
            }
            Self::BattleOver => write!(f, "the battle has ended"),
        }
    }
}

impl std::error::Error for TurnError {}

#[cfg(test)]
mod tests {
    use super::{
        ACTION_POINTS_PER_TURN, BattleUnit, BattleUnitId, Charge, NotEnoughActionPoints, Timeline,
        Turn, TurnError,
    };
    use crate::{BaseStats, Id, Monster, StatGrowth, TeamId, Unit};
    use pretty_assertions::assert_eq;

    fn unit(speed: u32, team: TeamId) -> BattleUnit {
        let monster = Monster {
            name: "Slime".to_string(),
            description: String::new(),
            base_stats: BaseStats {
                health: 1,
                mana: 1,
                movement: 1,
                jump: 1,
                strength: 1,
                speed: 1,
            },
            base_attack: 1,
            skills: Vec::new(),
            growth: StatGrowth::default(),
            threat: crate::Threat::default(),
        };
        let mut unit = Unit::new_monster(Id::from_name("Slime"), &monster);
        unit.stats.speed = speed;
        BattleUnit::new(unit, team)
    }

    /// Enemies with the given speeds, placed in this order.
    fn enemies(speeds: &[u32]) -> Vec<BattleUnit> {
        speeds
            .iter()
            .map(|speed| unit(*speed, TeamId::Enemy))
            .collect()
    }

    fn ids(units: &[BattleUnit]) -> impl Iterator<Item = BattleUnitId> {
        (0..units.len()).map(BattleUnitId)
    }

    /// A timeline of `units`, placed in this order, with the given charge times instead of the start values.
    fn timeline_with_charge_times(units: &[BattleUnit], charge_times: &[u32]) -> Timeline {
        let mut timeline = Timeline {
            charges: ids(units)
                .zip(charge_times)
                .map(|(unit, charge_time)| Charge {
                    unit,
                    charge_time: *charge_time,
                })
                .collect(),
            active: None,
        };
        timeline.active = timeline.next_turn(units);
        timeline
    }

    fn active_unit(timeline: &Timeline) -> BattleUnitId {
        timeline.active().unwrap().unit
    }

    /// Ends `count` turns, each with the action points the unit has, and returns whose turns they were.
    fn take_turns(
        timeline: &mut Timeline,
        units: &[BattleUnit],
        count: usize,
    ) -> Vec<BattleUnitId> {
        (0..count)
            .map(|_| {
                let unit = active_unit(timeline);
                timeline.end_turn(unit, units).unwrap();
                unit
            })
            .collect()
    }

    #[test]
    fn every_unit_starts_at_the_threshold_plus_its_speed() {
        let units = enemies(&[3, 7]);

        let timeline = Timeline::start(ids(&units), &units);

        assert_eq!(Some(103), timeline.charge_time(BattleUnitId(0)));
        assert_eq!(Some(107), timeline.charge_time(BattleUnitId(1)));
    }

    #[test]
    fn a_unit_twice_as_fast_as_another_acts_about_twice_as_often() {
        let units = enemies(&[10, 20]);
        let mut timeline = Timeline::start(ids(&units), &units);

        let turns = take_turns(&mut timeline, &units, 300);

        let slow = turns
            .iter()
            .filter(|unit| **unit == BattleUnitId(0))
            .count();
        let fast = turns
            .iter()
            .filter(|unit| **unit == BattleUnitId(1))
            .count();
        let ratio = fast as f32 / slow as f32;
        assert!((1.9..=2.1).contains(&ratio), "{fast} to {slow} turns");
    }

    #[test]
    fn the_first_turns_go_to_the_fastest_units() {
        let units = enemies(&[3, 9, 6]);
        let mut timeline = Timeline::start(ids(&units), &units);

        let turns = take_turns(&mut timeline, &units, 3);

        assert_eq!(
            vec![BattleUnitId(1), BattleUnitId(2), BattleUnitId(0)],
            turns
        );
    }

    #[test]
    fn the_highest_charge_time_acts_first_even_if_slower() {
        let units = enemies(&[9, 3]);

        let timeline = timeline_with_charge_times(&units, &[100, 101]);

        assert_eq!(BattleUnitId(1), active_unit(&timeline));
    }

    #[test]
    fn on_equal_charge_time_the_faster_unit_acts_first() {
        let units = enemies(&[3, 9]);

        let timeline = timeline_with_charge_times(&units, &[100, 100]);

        assert_eq!(BattleUnitId(1), active_unit(&timeline));
    }

    #[test]
    fn on_equal_charge_time_speed_goes_before_team() {
        let units = vec![unit(3, TeamId::Player), unit(9, TeamId::Enemy)];

        let timeline = timeline_with_charge_times(&units, &[100, 100]);

        assert_eq!(BattleUnitId(1), active_unit(&timeline));
    }

    #[test]
    fn on_equal_charge_time_and_speed_the_players_team_acts_first() {
        let units = vec![unit(5, TeamId::Enemy), unit(5, TeamId::Player)];

        let timeline = timeline_with_charge_times(&units, &[100, 100]);

        assert_eq!(BattleUnitId(1), active_unit(&timeline));
    }

    #[test]
    fn on_equal_charge_time_speed_and_team_the_unit_placed_first_acts_first() {
        let units = vec![
            unit(5, TeamId::Enemy),
            unit(5, TeamId::Player),
            unit(5, TeamId::Player),
        ];
        // Placed in the order 0, 2, 1.
        let placement = [BattleUnitId(0), BattleUnitId(2), BattleUnitId(1)];

        let mut timeline = Timeline::start(placement, &units);

        let turns = take_turns(&mut timeline, &units, 3);
        assert_eq!(placement[1..], turns[..2]);
        assert_eq!(BattleUnitId(0), turns[2]);
    }

    #[test]
    fn computing_upcoming_turns_does_not_change_the_timeline() {
        let units = enemies(&[4, 7, 11]);
        let timeline = Timeline::start(ids(&units), &units);
        let before = timeline.clone();

        let _ = timeline.upcoming(20, &units);

        assert_eq!(before, timeline);
    }

    #[test]
    fn upcoming_turns_match_the_turns_then_taken() {
        let units = enemies(&[4, 7, 11]);
        let mut timeline = Timeline::start(ids(&units), &units);

        let upcoming = timeline.upcoming(20, &units);
        let taken = take_turns(&mut timeline, &units, 20);

        assert_eq!(upcoming, taken);
    }

    #[test]
    fn upcoming_turns_start_with_the_active_unit() {
        let units = enemies(&[4, 7, 11]);
        let timeline = Timeline::start(ids(&units), &units);

        let upcoming = timeline.upcoming(8, &units);

        assert_eq!(8, upcoming.len());
        assert_eq!(active_unit(&timeline), upcoming[0]);
    }

    #[test]
    fn upcoming_turns_count_the_active_units_unspent_action_points() {
        let units = enemies(&[10, 10]);
        let mut timeline = Timeline::start(ids(&units), &units);
        timeline.active.as_mut().unwrap().action_points = 0;

        let upcoming = timeline.upcoming(3, &units);
        let taken = take_turns(&mut timeline, &units, 3);

        assert_eq!(upcoming, taken);
    }

    #[test]
    fn ending_a_turn_subtracts_100_and_adds_10_per_unspent_action_point() {
        let units = enemies(&[20, 10]);

        for unspent in 0..=ACTION_POINTS_PER_TURN {
            let mut timeline = Timeline::start(ids(&units), &units);
            timeline.active.as_mut().unwrap().action_points = unspent;

            timeline.end_turn(BattleUnitId(0), &units).unwrap();

            assert_eq!(
                Some(120 - 100 + 10 * unspent),
                timeline.charge_time(BattleUnitId(0))
            );
        }
    }

    #[test]
    fn ending_a_turn_passes_the_turn_to_the_next_unit() {
        let units = enemies(&[20, 10]);
        let mut timeline = Timeline::start(ids(&units), &units);

        let next = timeline.end_turn(BattleUnitId(0), &units).unwrap();

        let turn = Turn {
            unit: BattleUnitId(1),
            action_points: ACTION_POINTS_PER_TURN,
            movement_left: 0,
        };
        assert_eq!(Some(turn), next);
        assert_eq!(Some(turn), timeline.active());
    }

    #[test]
    fn nobody_ticks_while_a_unit_can_act() {
        let units = enemies(&[20, 10]);
        let mut timeline = Timeline::start(ids(&units), &units);

        timeline.end_turn(BattleUnitId(0), &units).unwrap();

        assert_eq!(Some(110), timeline.charge_time(BattleUnitId(1)));
    }

    #[test]
    fn once_nobody_can_act_every_unit_adds_its_speed_until_someone_can() {
        let units = enemies(&[20, 10]);
        let mut timeline = Timeline::start(ids(&units), &units);
        // Both end with all their action points: 120 -> 60 and 110 -> 50.
        take_turns(&mut timeline, &units, 2);

        // Two ticks bring the faster unit to 60 + 2 * 20.
        assert_eq!(Some(100), timeline.charge_time(BattleUnitId(0)));
        assert_eq!(Some(50 + 2 * 10), timeline.charge_time(BattleUnitId(1)));
        assert_eq!(BattleUnitId(0), active_unit(&timeline));
    }

    #[test]
    fn a_unit_starts_each_turn_with_4_action_points() {
        let units = enemies(&[20, 10]);
        let mut timeline = Timeline::start(ids(&units), &units);

        for _ in 0..10 {
            assert_eq!(4, timeline.active().unwrap().action_points);
            timeline.active.as_mut().unwrap().action_points = 1;
            let unit = active_unit(&timeline);
            timeline.end_turn(unit, &units).unwrap();
        }
    }

    #[test]
    fn every_unit_gets_turns() {
        let units = enemies(&[1, 5, 50]);
        let timeline = Timeline::start(ids(&units), &units);

        let upcoming = timeline.upcoming(100, &units);

        for unit in ids(&units) {
            assert!(upcoming.contains(&unit), "{unit:?}");
        }
    }

    #[test]
    fn ending_another_units_turn_fails_and_changes_nothing() {
        let units = enemies(&[20, 10]);
        let mut timeline = Timeline::start(ids(&units), &units);
        let before = timeline.clone();

        let result = timeline.end_turn(BattleUnitId(1), &units);

        assert_eq!(Err(TurnError::NotTheActiveUnit(BattleUnitId(0))), result);
        assert_eq!(before, timeline);
    }

    #[test]
    fn units_without_speed_stop_taking_turns_instead_of_ticking_forever() {
        let units = enemies(&[0, 0]);
        let mut timeline = Timeline::start(ids(&units), &units);

        let turns = take_turns(&mut timeline, &units, 2);

        assert_eq!(vec![BattleUnitId(0), BattleUnitId(1)], turns);
        assert_eq!(None, timeline.active());
        assert_eq!(
            Err(TurnError::NoActiveUnit),
            timeline.end_turn(BattleUnitId(0), &units)
        );
        assert!(timeline.upcoming(8, &units).is_empty());
    }

    #[test]
    fn spending_action_points_takes_them_from_the_turn() {
        let mut turn = Turn::start(BattleUnitId(0));

        assert_eq!(Ok(()), turn.spend_action_points(3));
        assert_eq!(ACTION_POINTS_PER_TURN - 3, turn.action_points);
    }

    #[test]
    fn spending_more_action_points_than_left_fails_and_changes_nothing() {
        let mut turn = Turn::start(BattleUnitId(0));

        let result = turn.spend_action_points(ACTION_POINTS_PER_TURN + 1);

        assert_eq!(Err(NotEnoughActionPoints), result);
        assert_eq!(Turn::start(BattleUnitId(0)), turn);
    }

    #[test]
    fn only_the_active_units_turn_can_be_changed() {
        let units = enemies(&[20, 10]);
        let mut timeline = Timeline::start(ids(&units), &units);

        assert!(timeline.active_turn_mut(BattleUnitId(0)).is_ok());
        assert_eq!(
            Err(TurnError::NotTheActiveUnit(BattleUnitId(0))),
            timeline.active_turn_mut(BattleUnitId(1)).map(|turn| *turn)
        );
    }
}
