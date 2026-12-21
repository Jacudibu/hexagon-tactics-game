use crate::AppState;
use crate::battle::unit_stat_popups::SCREEN_MARGIN;
use crate::battle::{BattleSystems, EndTurnCommand};
use crate::map::ActiveUnitHighlights;
use bevy::feathers::constants::{fonts, size};
use bevy::feathers::controls::{ButtonVariant, FeathersButton};
use bevy::feathers::font_styles::InheritableFont;
use bevy::feathers::theme::{InheritableThemeTextColor, ThemedText};
use bevy::feathers::tokens;
use bevy::prelude::*;
use bevy::ui_widgets::Activate;
use simulation::{Battle, TeamOwner, Turn};

/// The active unit's turn: its tile is highlighted on the map, and during the turn of a unit the player
/// controls, its action points and the "End turn" button are shown in the lower right corner.
///
/// The camera does not move to the active unit.
pub(super) struct TurnUiPlugin;
impl Plugin for TurnUiPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(OnEnter(AppState::Battle), turn_controls_root.spawn());
        app.add_systems(
            Update,
            (update_active_unit_highlight, rebuild_turn_controls)
                .run_if(resource_exists_and_changed::<Battle>)
                .run_if(in_state(AppState::Battle))
                .after(BattleSystems::Commands),
        );
    }
}

/// The active unit's turn, if the player controls it.
fn players_turn(battle: &Battle) -> Option<Turn> {
    battle.active_turn().filter(|turn| {
        battle
            .unit(turn.unit)
            .is_some_and(|unit| unit.team.owner() == TeamOwner::Player)
    })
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

#[derive(Component, Clone, Default)]
struct TurnControlsRoot;

fn turn_controls_root() -> impl SceneList {
    bsn! {
        TurnControlsRoot
        DespawnOnExit<AppState>(AppState::Battle)
        Node {
            position_type: PositionType::Absolute,
            right: vh(SCREEN_MARGIN),
            bottom: vh(SCREEN_MARGIN),
            display: Display::Flex,
            flex_direction: FlexDirection::Row,
            align_items: AlignItems::Center,
            column_gap: px(12),
        }
    }
}

fn rebuild_turn_controls(
    mut commands: Commands,
    root: Single<Entity, With<TurnControlsRoot>>,
    battle: Res<Battle>,
) {
    let root = root.entity();
    commands.entity(root).despawn_related::<Children>();

    if let Some(turn) = players_turn(&battle) {
        commands.spawn_scene(action_points(root, turn.action_points));
        commands.spawn_scene(end_turn_button(root));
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

/// Ends the active unit's turn, if the player controls it.
fn end_turn(
    _activate: On<Activate>,
    battle: Res<Battle>,
    mut end_turn: MessageWriter<EndTurnCommand>,
) {
    if let Some(turn) = players_turn(&battle) {
        end_turn.write(EndTurnCommand { unit: turn.unit });
    }
}

#[cfg(test)]
mod tests {
    use super::{end_turn, update_active_unit_highlight};
    use crate::battle::BattleSystems;
    use crate::battle::test_support::{battle_app, turns_app};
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
}
