use crate::AppState;
use crate::battle::move_animation::UnitsMoving;
use crate::battle::unit_actions::SelectedUnitAction;
use crate::battle::unit_stat_popups::SCREEN_MARGIN;
use crate::battle::{BattleSystems, EndTurnCommand, players_turn};
use crate::map::ActiveUnitHighlights;
use bevy::feathers::constants::{fonts, size};
use bevy::feathers::controls::{ButtonVariant, FeathersButton};
use bevy::feathers::font_styles::InheritableFont;
use bevy::feathers::theme::{InheritableThemeTextColor, ThemedText};
use bevy::feathers::tokens;
use bevy::prelude::*;
use bevy::ui::InteractionDisabled;
use bevy::ui_widgets::Activate;
use simulation::Battle;

/// The active unit's turn: its tile is highlighted on the map, and during the turn of a unit the player
/// controls, its action points, the "Move" button and the "End turn" button are shown at the bottom
/// center of the screen. The buttons are disabled while a unit is moving.
///
/// The camera does not move to the active unit.
pub(super) struct TurnUiPlugin;
impl Plugin for TurnUiPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(OnEnter(AppState::Battle), turn_controls_root.spawn());
        app.add_systems(
            Update,
            update_active_unit_highlight
                .run_if(resource_exists_and_changed::<Battle>)
                .run_if(in_state(AppState::Battle))
                .after(BattleSystems::Commands),
        );
        app.add_systems(
            Update,
            rebuild_turn_controls
                .run_if(resource_exists::<Battle>)
                .run_if(in_state(AppState::Battle))
                .after(BattleSystems::UnitEntities),
        );
    }
}

/// Highlights the tile of the active unit, or nothing while no unit is active.
fn update_active_unit_highlight(mut commands: Commands, battle: Res<Battle>) {
    match battle
        .active_turn()
        .and_then(|turn| battle.position(turn.unit))
    {
        Some(tile) => commands.insert_resource(ActiveUnitHighlights { tile }),
        None => commands.remove_resource::<ActiveUnitHighlights>(),
    }
}

/// What the turn controls show.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
struct TurnControls {
    action_points: u32,
    in_move_mode: bool,
    /// Whether the buttons are disabled, as a unit is moving.
    disabled: bool,
}

/// A row as wide as the screen, which only its children block picking in.
#[derive(Component, Clone, Default)]
struct TurnControlsRoot {
    /// What the controls show now, `None` if nothing is shown.
    shown: Option<TurnControls>,
}

fn turn_controls_root() -> impl SceneList {
    bsn! {
        TurnControlsRoot
        DespawnOnExit<AppState>(AppState::Battle)
        Node {
            position_type: PositionType::Absolute,
            left: px(0),
            right: px(0),
            bottom: vh(SCREEN_MARGIN),
            display: Display::Flex,
            flex_direction: FlexDirection::Row,
            justify_content: JustifyContent::Center,
            align_items: AlignItems::Center,
            column_gap: px(12),
        }
        Pickable {
            should_block_lower: false,
            is_hoverable: false,
        }
    }
}

/// Rebuilds the controls whenever what they show changes.
fn rebuild_turn_controls(
    mut commands: Commands,
    mut root: Single<(Entity, &mut TurnControlsRoot)>,
    battle: Res<Battle>,
    action: Option<Res<State<SelectedUnitAction>>>,
    moving: UnitsMoving,
) {
    let in_move_mode = action.is_some_and(|action| *action.get() == SelectedUnitAction::Move);
    let wanted = players_turn(&battle).map(|turn| TurnControls {
        action_points: turn.action_points,
        in_move_mode,
        disabled: moving.any(),
    });
    let (root, shown) = &mut *root;
    if shown.shown == wanted {
        return;
    }
    shown.shown = wanted;

    let root = *root;
    commands.entity(root).despawn_related::<Children>();
    let Some(controls) = wanted else {
        return;
    };

    commands.spawn_scene(action_points(root, controls.action_points));
    let buttons = [
        commands
            .spawn_scene(move_button(root, controls.in_move_mode))
            .id(),
        commands.spawn_scene(end_turn_button(root)).id(),
    ];
    if controls.disabled {
        for button in buttons {
            commands.entity(button).insert(InteractionDisabled);
        }
    }
}

fn action_points(parent: Entity, action_points: u32) -> impl Scene {
    let text = format!("{action_points} AP");
    bsn! {
        ChildOf(parent)
        Node
        InheritableFont {
            font: fonts::BOLD,
            font_size: size::MEDIUM_FONT,
            weight: FontWeight::BOLD,
        }
        InheritableThemeTextColor(tokens::TEXT_MAIN)
        Children [
            Text(text) ThemedText
        ]
    }
}

/// Highlighted while in move mode.
fn move_button(parent: Entity, in_move_mode: bool) -> impl Scene {
    let variant = ButtonVariant::selected(in_move_mode);
    bsn! {
        ChildOf(parent)
        @FeathersButton {
            @caption: bsn! { Text("Move") ThemedText },
            @variant: variant,
        }
        AccessibleLabel("Move")
        on(toggle_move_mode)
    }
}

fn end_turn_button(parent: Entity) -> impl Scene {
    bsn! {
        ChildOf(parent)
        @FeathersButton {
            @caption: bsn! { Text("End turn") ThemedText },
            @variant: ButtonVariant::Primary,
        }
        AccessibleLabel("End turn")
        on(end_turn)
    }
}

/// Enters move mode during the turn of a unit the player controls, or leaves it again.
fn toggle_move_mode(
    _activate: On<Activate>,
    battle: Res<Battle>,
    action: Res<State<SelectedUnitAction>>,
    mut next_action: ResMut<NextState<SelectedUnitAction>>,
    moving: UnitsMoving,
) {
    if moving.any() {
        return;
    }
    if *action.get() == SelectedUnitAction::Move {
        next_action.set(SelectedUnitAction::None);
    } else if players_turn(&battle).is_some() {
        next_action.set(SelectedUnitAction::Move);
    }
}

/// Ends the active unit's turn, if the player controls it and no unit is moving.
fn end_turn(
    _activate: On<Activate>,
    battle: Res<Battle>,
    moving: UnitsMoving,
    mut end_turn: MessageWriter<EndTurnCommand>,
) {
    if moving.any() {
        return;
    }
    if let Some(turn) = players_turn(&battle) {
        end_turn.write(EndTurnCommand { unit: turn.unit });
    }
}

#[cfg(test)]
mod tests {
    use super::{end_turn, toggle_move_mode, update_active_unit_highlight};
    use crate::battle::BattleSystems;
    use crate::battle::test_support::{battle_app, turns_app};
    use crate::battle::unit_actions::SelectedUnitAction;
    use crate::map::ActiveUnitHighlights;
    use bevy::prelude::*;
    use bevy::ui_widgets::Activate;
    use simulation::{Battle, Hex};

    fn with_highlight(mut app: App) -> App {
        app.add_systems(
            Update,
            update_active_unit_highlight
                .run_if(resource_exists_and_changed::<Battle>)
                .after(BattleSystems::Commands),
        );
        app.update();
        app
    }

    fn active_unit_tile(app: &App) -> Hex {
        let battle = app.world().resource::<Battle>();
        battle.position(battle.active_turn().unwrap().unit).unwrap()
    }

    #[test]
    fn the_active_units_tile_is_highlighted() {
        let app = with_highlight(turns_app());

        let highlight = app.world().resource::<ActiveUnitHighlights>();
        assert_eq!(active_unit_tile(&app), highlight.tile);
    }

    #[test]
    fn nothing_is_highlighted_while_placing() {
        let app = with_highlight(battle_app());

        assert!(app.world().get_resource::<ActiveUnitHighlights>().is_none());
    }

    #[test]
    fn pressing_end_turn_ends_the_active_units_turn() {
        let mut app = with_highlight(turns_app());
        let battle = app.world().resource::<Battle>();
        let active = battle.active_turn().unwrap().unit;
        let next = battle.upcoming_turns(2)[1];
        let button = app.world_mut().spawn_empty().observe(end_turn).id();

        app.world_mut().trigger(Activate { entity: button });
        app.update();

        let battle = app.world().resource::<Battle>();
        assert_ne!(Some(active), battle.active_turn().map(|turn| turn.unit));
        let highlight = app.world().resource::<ActiveUnitHighlights>();
        assert_eq!(battle.position(next), Some(highlight.tile));
    }

    fn action(app: &App) -> SelectedUnitAction {
        *app.world().resource::<State<SelectedUnitAction>>().get()
    }

    #[test]
    fn pressing_move_enters_move_mode_and_pressing_it_again_leaves_it() {
        let mut app = turns_app();
        let button = app.world_mut().spawn_empty().observe(toggle_move_mode).id();

        app.world_mut().trigger(Activate { entity: button });
        app.update();
        assert_eq!(SelectedUnitAction::Move, action(&app));

        app.world_mut().trigger(Activate { entity: button });
        app.update();
        assert_eq!(SelectedUnitAction::None, action(&app));
    }

    #[test]
    fn move_mode_cannot_be_entered_while_placing() {
        let mut app = battle_app();
        let button = app.world_mut().spawn_empty().observe(toggle_move_mode).id();

        app.world_mut().trigger(Activate { entity: button });
        app.update();

        assert_eq!(SelectedUnitAction::None, action(&app));
    }
}
