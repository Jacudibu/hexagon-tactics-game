//! What moving costs: action points buy steps, which last until the end of the turn.
//!
//! Spending [MOVEMENT_COST] action points lets a unit move as many steps as its `movement` stat. Those
//! steps can be spread over several moves in the same turn; leftover steps expire when the turn ends.
//! A move longer than the steps left buys the missing ones automatically, [MOVEMENT_COST] at a time.

use super::Turn;

/// The action points that buy a unit as many steps as its `movement` stat. A placeholder.
pub const MOVEMENT_COST: u32 = 2;

/// The deepest fluid a unit can move through, in blocks.
pub const MAX_FLUID_DEPTH: u8 = 1;

/// What a move of a number of steps does to a turn.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct MovementCost {
    /// The action points spent to buy the steps the turn's movement does not cover.
    pub(super) action_points: u32,
    /// The steps left in the turn after the move.
    pub(super) movement_left: u32,
}

/// What moving `steps` costs a unit with `movement` in `turn`, or `None` if it cannot buy enough steps.
pub(super) fn movement_cost(turn: &Turn, movement: u8, steps: u32) -> Option<MovementCost> {
    let missing = steps.saturating_sub(turn.movement_left);
    let purchases = match missing {
        0 => 0,
        _ if movement == 0 => return None,
        _ => missing.div_ceil(u32::from(movement)),
    };

    let action_points = purchases.checked_mul(MOVEMENT_COST)?;
    if turn.action_points < action_points {
        return None;
    }

    Some(MovementCost {
        action_points,
        movement_left: turn.movement_left + purchases * u32::from(movement) - steps,
    })
}

/// The most steps a unit with `movement` can move in `turn`, spending all the action points it can on them.
pub(super) fn max_steps(turn: &Turn, movement: u8) -> u32 {
    let purchases = turn.action_points / MOVEMENT_COST;
    turn.movement_left
        .saturating_add(purchases.saturating_mul(u32::from(movement)))
}

#[cfg(test)]
mod tests {
    use super::{MOVEMENT_COST, MovementCost, max_steps, movement_cost};
    use crate::battle::{BattleUnitId, Turn};
    use pretty_assertions::assert_eq;

    fn turn(action_points: u32, movement_left: u32) -> Turn {
        Turn {
            unit: BattleUnitId(0),
            action_points,
            movement_left,
        }
    }

    #[test]
    fn moving_within_the_movement_left_costs_no_action_points() {
        let cost = movement_cost(&turn(4, 3), 3, 2);

        assert_eq!(
            Some(MovementCost {
                action_points: 0,
                movement_left: 1
            }),
            cost
        );
    }

    #[test]
    fn moving_without_movement_left_buys_movement_steps_for_2_action_points() {
        let cost = movement_cost(&turn(4, 0), 3, 1);

        assert_eq!(
            Some(MovementCost {
                action_points: MOVEMENT_COST,
                movement_left: 2
            }),
            cost
        );
    }

    #[test]
    fn a_move_longer_than_the_movement_left_buys_the_missing_steps() {
        // One step is left, four more are missing: two purchases of three steps.
        let cost = movement_cost(&turn(4, 1), 3, 5);

        assert_eq!(
            Some(MovementCost {
                action_points: 2 * MOVEMENT_COST,
                movement_left: 2
            }),
            cost
        );
    }

    #[test]
    fn a_move_needing_more_action_points_than_left_is_impossible() {
        assert_eq!(None, movement_cost(&turn(3, 0), 3, 4));
    }

    #[test]
    fn a_unit_without_movement_can_only_use_the_movement_left() {
        assert_eq!(None, movement_cost(&turn(4, 0), 0, 1));
        assert_eq!(
            Some(MovementCost {
                action_points: 0,
                movement_left: 0
            }),
            movement_cost(&turn(4, 1), 0, 1)
        );
    }

    #[test]
    fn max_steps_spends_every_pair_of_action_points() {
        assert_eq!(1 + 2 * 3, max_steps(&turn(5, 1), 3));
        assert_eq!(0, max_steps(&turn(1, 0), 3));
    }

    #[test]
    fn every_step_up_to_max_steps_is_affordable_and_none_beyond() {
        for (action_points, movement_left, movement) in [(4, 0, 3), (4, 2, 3), (3, 1, 2), (0, 2, 4)]
        {
            let turn = turn(action_points, movement_left);
            let max = max_steps(&turn, movement);

            for steps in 0..=max {
                assert!(movement_cost(&turn, movement, steps).is_some(), "{steps}");
            }
            assert_eq!(None, movement_cost(&turn, movement, max + 1));
        }
    }
}
