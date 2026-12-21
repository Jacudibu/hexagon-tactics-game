use crate::AppState;
use crate::battle::move_animation::{UnitsMoving, no_unit_is_moving};
use crate::battle::{BattleEnded, BattleSystems, TurnEnded};
use bevy::ecs::system::SystemParam;
use bevy::input::mouse::AccumulatedMouseMotion;
use bevy::prelude::*;
use bevy::window::PrimaryWindow;
use simulation::{Battle, Id, Skill};

/// What the player is about to do with the active unit, chosen with the buttons next to "End turn".
/// Only one action is chosen at a time.
///
/// - A right-click goes back to [SelectedUnitAction::None], unless the mouse was dragged while the button
///   was held, so dragging still turns the camera.
/// - The end of the turn or of the battle goes back to [SelectedUnitAction::None] as well.
/// - While an action is chosen, clicks are meant for it, so selecting units is not possible. Hovering is.
pub(super) struct UnitActionsPlugin;
impl Plugin for UnitActionsPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(
            Update,
            (
                leave_action_on_right_click.run_if(no_unit_is_moving),
                leave_action_when_the_turn_ends.run_if(on_message::<TurnEnded>),
                leave_action_when_the_battle_ends.run_if(on_message::<BattleEnded>),
            )
                .run_if(in_state(AppState::Battle))
                .after(BattleSystems::Commands),
        );
    }
}

/// See [UnitActionsPlugin].
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Default, SubStates)]
#[source(AppState = AppState::Battle)]
pub(super) enum SelectedUnitAction {
    #[default]
    None,
    /// The reachable tiles are highlighted, and clicking one moves the active unit there.
    Move,
    /// The tiles in the skill's range are highlighted, and clicking a valid target uses the skill on it.
    Attack(Id<Skill>),
}

/// Whether an attack is chosen, whichever skill it uses: [SelectedUnitAction::Attack].
///
/// Switching from one skill to another stays in attack mode.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub(super) struct AttackMode;

impl ComputedStates for AttackMode {
    type SourceStates = SelectedUnitAction;

    fn compute(action: SelectedUnitAction) -> Option<Self> {
        matches!(action, SelectedUnitAction::Attack(_)).then_some(Self)
    }
}

/// The farthest the mouse may move while the right button is held for the release to still count as a
/// click, in logical pixels.
const MAX_CLICK_DRAG: f32 = 5.0;

/// Whether units can be selected by clicking: the battle goes on, no action is chosen and no unit is moving.
#[derive(SystemParam)]
pub(super) struct UnitSelectability<'w, 's> {
    battle: Option<Res<'w, Battle>>,
    action: Option<Res<'w, State<SelectedUnitAction>>>,
    moving: UnitsMoving<'w, 's>,
}

impl UnitSelectability<'_, '_> {
    #[must_use]
    pub(super) fn allowed(&self) -> bool {
        // The state only exists during a battle.
        self.battle
            .as_ref()
            .is_some_and(|battle| battle.outcome().is_none())
            && self
                .action
                .as_ref()
                .is_some_and(|action| *action.get() == SelectedUnitAction::None)
            && !self.moving.any()
    }
}

/// Run condition: units can be selected, see [UnitSelectability].
pub(super) fn can_select_units(selectability: UnitSelectability) -> bool {
    selectability.allowed()
}

/// Tells right-clicks from right-drags.
///
/// A drag shows in the mouse's motion, and in the cursor's position unless the cursor is locked while
/// dragging. Both are watched, so either one tells a drag.
#[derive(Default)]
struct RightClickTracker {
    /// While the right button is held: where the cursor was when it was pressed.
    pressed_at: Option<Option<Vec2>>,
    /// While the right button is held: how far the mouse moved since it was pressed.
    motion: f32,
}

impl RightClickTracker {
    /// Takes one frame of input and returns whether a right-click ended in it.
    fn update(
        &mut self,
        just_pressed: bool,
        just_released: bool,
        motion: f32,
        cursor: Option<Vec2>,
    ) -> bool {
        if just_pressed {
            self.pressed_at = Some(cursor);
            self.motion = 0.0;
        } else {
            self.motion += motion;
        }
        if !just_released {
            return false;
        }

        let Some(pressed_at) = self.pressed_at.take() else {
            return false;
        };
        let cursor_moved = pressed_at
            .zip(cursor)
            .is_some_and(|(from, to)| from.distance(to) > MAX_CLICK_DRAG);
        self.motion <= MAX_CLICK_DRAG && !cursor_moved
    }
}

fn leave_action_on_right_click(
    mouse: Res<ButtonInput<MouseButton>>,
    motion: Res<AccumulatedMouseMotion>,
    window: Option<Single<&Window, With<PrimaryWindow>>>,
    mut tracker: Local<RightClickTracker>,
    mut next_action: ResMut<NextState<SelectedUnitAction>>,
) {
    let clicked = tracker.update(
        mouse.just_pressed(MouseButton::Right),
        mouse.just_released(MouseButton::Right),
        motion.delta.length(),
        window.and_then(|window| window.cursor_position()),
    );
    if clicked {
        next_action.set(SelectedUnitAction::None);
    }
}

fn leave_action_when_the_turn_ends(
    mut ended: MessageReader<TurnEnded>,
    mut next_action: ResMut<NextState<SelectedUnitAction>>,
) {
    ended.clear();
    next_action.set(SelectedUnitAction::None);
}

fn leave_action_when_the_battle_ends(
    mut ended: MessageReader<BattleEnded>,
    mut next_action: ResMut<NextState<SelectedUnitAction>>,
) {
    ended.clear();
    next_action.set(SelectedUnitAction::None);
}

#[cfg(test)]
mod tests {
    use super::{
        MAX_CLICK_DRAG, RightClickTracker, SelectedUnitAction, UnitActionsPlugin, can_select_units,
    };
    use crate::battle::EndTurnCommand;
    use crate::battle::test_support::{lose_battle, turns_app};
    use bevy::input::mouse::AccumulatedMouseMotion;
    use bevy::prelude::*;
    use simulation::Battle;

    const CURSOR: Option<Vec2> = Some(Vec2::new(100.0, 100.0));

    #[test]
    fn pressing_and_releasing_the_right_button_without_moving_is_a_click() {
        let mut tracker = RightClickTracker::default();

        assert!(!tracker.update(true, false, 0.0, CURSOR));
        assert!(tracker.update(false, true, 0.0, CURSOR));
    }

    #[test]
    fn a_click_in_a_single_frame_counts() {
        let mut tracker = RightClickTracker::default();

        assert!(tracker.update(true, true, 0.0, CURSOR));
    }

    #[test]
    fn a_slight_wobble_is_still_a_click() {
        let mut tracker = RightClickTracker::default();
        tracker.update(true, false, 0.0, CURSOR);
        tracker.update(false, false, MAX_CLICK_DRAG / 2.0, CURSOR);

        let nearby = CURSOR.map(|cursor| cursor + Vec2::splat(1.0));
        assert!(tracker.update(false, true, MAX_CLICK_DRAG / 2.0, nearby));
    }

    #[test]
    fn dragging_the_mouse_with_the_right_button_is_not_a_click() {
        let mut tracker = RightClickTracker::default();
        tracker.update(true, false, 0.0, CURSOR);
        tracker.update(false, false, MAX_CLICK_DRAG, CURSOR);

        assert!(!tracker.update(false, true, 1.0, CURSOR));
        // The next click counts again.
        tracker.update(true, false, 0.0, CURSOR);
        assert!(tracker.update(false, true, 0.0, CURSOR));
    }

    #[test]
    fn moving_the_cursor_with_the_right_button_is_not_a_click() {
        let mut tracker = RightClickTracker::default();
        tracker.update(true, false, 0.0, CURSOR);

        let far = CURSOR.map(|cursor| cursor + Vec2::new(MAX_CLICK_DRAG + 1.0, 0.0));
        assert!(!tracker.update(false, true, 0.0, far));
    }

    #[test]
    fn a_click_outside_the_window_counts_by_the_mouse_motion() {
        let mut tracker = RightClickTracker::default();

        tracker.update(true, false, 0.0, None);
        assert!(tracker.update(false, true, 0.0, None));
        tracker.update(true, false, 0.0, None);
        assert!(!tracker.update(false, true, MAX_CLICK_DRAG + 1.0, None));
    }

    #[test]
    fn releasing_without_pressing_first_is_not_a_click() {
        let mut tracker = RightClickTracker::default();

        assert!(!tracker.update(false, true, 0.0, CURSOR));
    }

    fn app() -> App {
        let mut app = turns_app();
        app.init_resource::<ButtonInput<MouseButton>>();
        app.init_resource::<AccumulatedMouseMotion>();
        app.add_plugins(UnitActionsPlugin);
        app.world_mut()
            .resource_mut::<NextState<SelectedUnitAction>>()
            .set(SelectedUnitAction::Move);
        app.update();
        app
    }

    fn action(app: &App) -> SelectedUnitAction {
        *app.world().resource::<State<SelectedUnitAction>>().get()
    }

    #[test]
    fn a_right_click_leaves_the_action() {
        let mut app = app();
        assert_eq!(SelectedUnitAction::Move, action(&app));

        let mut mouse = app.world_mut().resource_mut::<ButtonInput<MouseButton>>();
        mouse.press(MouseButton::Right);
        app.update();
        let mut mouse = app.world_mut().resource_mut::<ButtonInput<MouseButton>>();
        mouse.clear();
        mouse.release(MouseButton::Right);
        app.update();
        app.update();

        assert_eq!(SelectedUnitAction::None, action(&app));
    }

    #[test]
    fn the_end_of_the_turn_leaves_the_action() {
        let mut app = app();
        let unit = app.world().resource::<Battle>().active_turn().unwrap().unit;

        app.world_mut().write_message(EndTurnCommand { unit });
        app.update();
        app.update();

        assert_eq!(SelectedUnitAction::None, action(&app));
    }

    #[test]
    fn the_end_of_the_battle_leaves_the_action_and_units_can_no_longer_be_selected() {
        let mut app = app();
        lose_battle(&mut app);
        app.update();

        assert_eq!(SelectedUnitAction::None, action(&app));
        // The battle has ended, though no action is chosen anymore.
        assert!(!app.world_mut().run_system_cached(can_select_units).unwrap());
    }
}
