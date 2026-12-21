use crate::AppState;
use crate::battle::move_animation::UnitsMoving;
use crate::battle::unit_actions::SelectedUnitAction;
use crate::battle::unit_stat_popups::SCREEN_MARGIN;
use crate::battle::{BattleSystems, EndTurnCommand, players_turn, turns_may_have_changed};
use crate::data::SkillManifest;
use crate::map::ActiveUnitHighlights;
use bevy::feathers::constants::{fonts, size};
use bevy::feathers::controls::{ButtonVariant, FeathersButton};
use bevy::feathers::font_styles::InheritableFont;
use bevy::feathers::theme::{InheritableThemeTextColor, ThemedText};
use bevy::feathers::tokens;
use bevy::prelude::*;
use bevy::ui::InteractionDisabled;
use bevy::ui_widgets::Activate;
use simulation::{Battle, Id, Skill};

/// The active unit's turn: its tile is highlighted on the map, and during the turn of a unit the player
/// controls, its action points, the "Move" button, one button per skill of the unit and the "End turn"
/// button are shown at the bottom center of the screen. The buttons are disabled while a unit is moving.
/// A skill's button is also disabled while the unit cannot afford the skill, unless its attack mode is
/// chosen, so the button can still leave it.
///
/// The camera does not move to the active unit.
pub(super) struct TurnUiPlugin;
impl Plugin for TurnUiPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(OnEnter(AppState::Battle), turn_controls_root.spawn());
        app.add_systems(
            Update,
            update_active_unit_highlight
                .run_if(turns_may_have_changed())
                .run_if(resource_exists::<Battle>)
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
#[derive(Clone, PartialEq, Eq, Debug)]
struct TurnControls {
    action_points: u32,
    in_move_mode: bool,
    skills: Vec<SkillControl>,
    /// Whether the buttons are disabled, as a unit is moving.
    disabled: bool,
}

/// What the button of one of the active unit's skills shows.
#[derive(Clone, PartialEq, Eq, Debug)]
struct SkillControl {
    skill: Id<Skill>,
    name: String,
    /// Whether the skill's attack mode is chosen.
    chosen: bool,
    /// Whether the unit has the action points to use the skill.
    affordable: bool,
}

/// The button entering and leaving the attack mode of `skill`.
#[derive(Component, Debug)]
struct SkillButton {
    skill: Id<Skill>,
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
    skills: Res<SkillManifest>,
    action: Option<Res<State<SelectedUnitAction>>>,
    moving: UnitsMoving,
) {
    let action = action.map_or(SelectedUnitAction::None, |action| *action.get());
    let wanted = players_turn(&battle).map(|turn| TurnControls {
        action_points: turn.action_points,
        in_move_mode: action == SelectedUnitAction::Move,
        skills: battle
            .unit(turn.unit)
            .map(|unit| unit.unit.skills.as_slice())
            .unwrap_or_default()
            .iter()
            .filter_map(|id| {
                let skill = skills.definitions.get(*id)?;
                Some(SkillControl {
                    skill: *id,
                    name: skill.name.clone(),
                    chosen: action == SelectedUnitAction::Attack(*id),
                    affordable: u32::from(skill.ap_cost) <= turn.action_points,
                })
            })
            .collect(),
        disabled: moving.any(),
    });
    let (root, shown) = &mut *root;
    if shown.shown == wanted {
        return;
    }
    shown.shown.clone_from(&wanted);

    let root = *root;
    commands.entity(root).despawn_related::<Children>();
    let Some(controls) = wanted else {
        return;
    };

    commands.spawn_scene(action_points(root, controls.action_points));
    let mut buttons = vec![
        commands
            .spawn_scene(move_button(root, controls.in_move_mode))
            .id(),
    ];
    for control in &controls.skills {
        let button = commands
            .spawn_scene(skill_button(root, &control.name, control.chosen))
            .insert(SkillButton {
                skill: control.skill,
            })
            .id();
        if !control.affordable && !control.chosen {
            commands.entity(button).insert(InteractionDisabled);
        }
        buttons.push(button);
    }
    buttons.push(commands.spawn_scene(end_turn_button(root)).id());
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

/// Highlighted while its attack mode is chosen.
fn skill_button(parent: Entity, name: &str, chosen: bool) -> impl Scene {
    let variant = ButtonVariant::selected(chosen);
    bsn! {
        ChildOf(parent)
        @FeathersButton {
            @caption: bsn! { Text(name) ThemedText },
            @variant: variant,
        }
        AccessibleLabel(name)
        on(toggle_attack_mode)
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

/// Enters the attack mode of the activated [SkillButton]'s skill during the turn of a unit the player
/// controls, if it can afford the skill, or leaves it again.
fn toggle_attack_mode(
    activate: On<Activate>,
    buttons: Query<&SkillButton>,
    battle: Res<Battle>,
    skills: Res<SkillManifest>,
    action: Res<State<SelectedUnitAction>>,
    mut next_action: ResMut<NextState<SelectedUnitAction>>,
    moving: UnitsMoving,
) {
    let Ok(button) = buttons.get(activate.entity) else {
        return;
    };
    if moving.any() {
        return;
    }
    let chosen = SelectedUnitAction::Attack(button.skill);
    if *action.get() == chosen {
        next_action.set(SelectedUnitAction::None);
        return;
    }
    let affordable = players_turn(&battle).is_some_and(|turn| {
        skills
            .definitions
            .get(button.skill)
            .is_some_and(|skill| u32::from(skill.ap_cost) <= turn.action_points)
    });
    if affordable {
        next_action.set(chosen);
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
    use super::{
        SkillButton, end_turn, toggle_attack_mode, toggle_move_mode, update_active_unit_highlight,
    };
    use crate::battle::test_support::{AIM, MELEE_ATTACK, ai_app, battle_app, turns_app};
    use crate::battle::unit_actions::SelectedUnitAction;
    use crate::battle::{BattleSystems, MoveUnitCommand, turns_may_have_changed};
    use crate::battle::{EndTurnCommand, UseSkillCommand};
    use crate::map::ActiveUnitHighlights;
    use bevy::ecs::message::Messages;
    use bevy::prelude::*;
    use bevy::ui_widgets::Activate;
    use simulation::{Battle, GameMap, Hex, TeamOwner};

    fn with_highlight(mut app: App) -> App {
        app.add_systems(
            Update,
            update_active_unit_highlight
                .run_if(turns_may_have_changed())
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
    fn the_highlight_follows_the_active_unit_when_it_moves() {
        let mut app = with_highlight(turns_app());
        let battle = app.world().resource::<Battle>();
        let unit = battle.active_turn().unwrap().unit;
        let to = battle.reachable_tiles(app.world().resource::<GameMap>(), unit)[0].hex;

        app.world_mut().write_message(MoveUnitCommand { unit, to });
        app.update();

        assert_eq!(to, app.world().resource::<ActiveUnitHighlights>().tile);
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

    #[test]
    fn the_player_cannot_end_the_turn_or_enter_move_mode_during_an_ai_turn() {
        let mut app = ai_app();
        loop {
            let mut battle = app.world_mut().resource_mut::<Battle>();
            let turn = battle.active_turn().unwrap();
            if battle.unit(turn.unit).unwrap().team.owner() == TeamOwner::Ai {
                break;
            }
            battle.end_turn(turn.unit).unwrap();
        }
        let end_turn_button = app.world_mut().spawn_empty().observe(end_turn).id();
        let move_button = app.world_mut().spawn_empty().observe(toggle_move_mode).id();

        app.world_mut().trigger(Activate {
            entity: end_turn_button,
        });
        app.world_mut().trigger(Activate {
            entity: move_button,
        });

        let commands = app.world().resource::<Messages<EndTurnCommand>>();
        assert_eq!(0, commands.iter_current_update_messages().count());
        app.update();
        assert_eq!(SelectedUnitAction::None, action(&app));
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

    fn skill_button(app: &mut App) -> Entity {
        app.world_mut()
            .spawn(SkillButton {
                skill: MELEE_ATTACK,
            })
            .observe(toggle_attack_mode)
            .id()
    }

    #[test]
    fn pressing_a_skill_enters_its_attack_mode_and_pressing_it_again_leaves_it() {
        let mut app = turns_app();
        let button = skill_button(&mut app);

        app.world_mut().trigger(Activate { entity: button });
        app.update();
        assert_eq!(SelectedUnitAction::Attack(MELEE_ATTACK), action(&app));

        app.world_mut().trigger(Activate { entity: button });
        app.update();
        assert_eq!(SelectedUnitAction::None, action(&app));
    }

    #[test]
    fn pressing_a_skill_in_move_mode_switches_to_its_attack_mode() {
        let mut app = turns_app();
        let move_button = app.world_mut().spawn_empty().observe(toggle_move_mode).id();
        let button = skill_button(&mut app);
        app.world_mut().trigger(Activate {
            entity: move_button,
        });
        app.update();

        app.world_mut().trigger(Activate { entity: button });
        app.update();

        assert_eq!(SelectedUnitAction::Attack(MELEE_ATTACK), action(&app));
    }

    #[test]
    fn a_skill_the_active_unit_cannot_afford_cannot_be_chosen() {
        let mut app = turns_app();
        let battle = app.world().resource::<Battle>();
        let unit = battle.active_turn().unwrap().unit;
        let tile = battle.position(unit).unwrap();
        // Aiming twice for 2 AP each spends all 4.
        for _ in 0..2 {
            app.world_mut().write_message(UseSkillCommand {
                unit,
                skill: AIM,
                target: tile,
            });
            app.update();
        }
        let battle = app.world().resource::<Battle>();
        let turn = battle.active_turn().unwrap();
        assert_eq!((unit, 0), (turn.unit, turn.action_points));
        let button = skill_button(&mut app);

        app.world_mut().trigger(Activate { entity: button });
        app.update();

        assert_eq!(SelectedUnitAction::None, action(&app));
    }
}
