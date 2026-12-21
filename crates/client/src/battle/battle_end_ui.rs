use crate::AppState;
use crate::battle::{BattleEnded, BattleSystems, ContinueRunCommand, EndRunCommand};
use bevy::feathers::constants::fonts;
use bevy::feathers::controls::{ButtonVariant, FeathersButton};
use bevy::feathers::font_styles::InheritableFont;
use bevy::feathers::theme::{InheritableThemeTextColor, ThemeBackgroundColor, ThemedText};
use bevy::feathers::tokens;
use bevy::prelude::*;
use bevy::ui_widgets::Activate;
use simulation::BattleOutcome;

/// Once the battle has ended, a screen over the whole battle says how it ended.
///
/// - Victory: a "Victory" panel with a "Continue" button, which leads to the reward, see [ContinueRunCommand].
/// - Defeat: a "Defeat" panel with a "Main menu" button, which ends the run, see [EndRunCommand].
///
/// The screen dims the battle behind it and blocks the pointer from reaching the map, so nothing there can
/// be hovered or clicked anymore. The camera can still be moved.
pub(super) struct BattleEndUiPlugin;
impl Plugin for BattleEndUiPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(
            Update,
            show_battle_end_screen
                .run_if(on_message::<BattleEnded>)
                .run_if(in_state(AppState::Battle))
                .after(BattleSystems::Commands),
        );
    }
}

/// The size of the title, in logical pixels.
const TITLE_FONT_SIZE: f32 = 48.0;

/// How much the battle behind the screen is dimmed.
const BACKDROP_ALPHA: f32 = 0.5;

/// Covers the whole battle once it has ended.
#[derive(Component, Clone, Default)]
struct BattleEndScreen;

/// The panel in the middle of the [BattleEndScreen], holding the title and the button. What a battle
/// brings, such as experience, can go between the two.
#[derive(Component, Clone, Default)]
struct BattleEndPanel;

/// What the [BattleEndScreen] shows for an outcome.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct BattleEndContent {
    title: &'static str,
    button: &'static str,
}

impl BattleEndContent {
    fn of(outcome: BattleOutcome) -> Self {
        match outcome {
            BattleOutcome::Victory => Self {
                title: "Victory",
                button: "Continue",
            },
            BattleOutcome::Defeat => Self {
                title: "Defeat",
                button: "Main menu",
            },
        }
    }
}

/// Shows the screen for the outcome, unless it is shown already.
fn show_battle_end_screen(
    mut commands: Commands,
    mut ended: MessageReader<BattleEnded>,
    screens: Query<(), With<BattleEndScreen>>,
) {
    let Some(ended) = ended.read().last() else {
        return;
    };
    if !screens.is_empty() {
        return;
    }

    let content = BattleEndContent::of(ended.outcome);
    let screen = commands.spawn_scene(backdrop()).id();
    let panel = commands.spawn_scene(panel(screen)).id();
    commands.spawn_scene(title(panel, content.title));
    let mut button = commands.spawn_scene(button(panel, content.button));
    match ended.outcome {
        BattleOutcome::Victory => button.observe(continue_run),
        BattleOutcome::Defeat => button.observe(end_run),
    };
}

fn backdrop() -> impl Scene {
    let color = Color::srgba(0.0, 0.0, 0.0, BACKDROP_ALPHA);
    bsn! {
        BattleEndScreen
        DespawnOnExit<AppState>(AppState::Battle)
        Node {
            position_type: PositionType::Absolute,
            left: px(0),
            right: px(0),
            top: px(0),
            bottom: px(0),
            display: Display::Flex,
            justify_content: JustifyContent::Center,
            align_items: AlignItems::Center,
        }
        BackgroundColor(color)
        // Above everything else of the battle, damage numbers included.
        GlobalZIndex(3)
    }
}

fn panel(parent: Entity) -> impl Scene {
    bsn! {
        BattleEndPanel
        ChildOf(parent)
        Node {
            display: Display::Flex,
            flex_direction: FlexDirection::Column,
            align_items: AlignItems::Center,
            padding: px(24),
            row_gap: px(24),
            min_width: px(240),
            border_radius: BorderRadius::all(px(4)),
        }
        ThemeBackgroundColor(tokens::WINDOW_BG)
    }
}

fn title(parent: Entity, text: &str) -> impl Scene {
    bsn! {
        ChildOf(parent)
        Node
        InheritableFont {
            font: fonts::BOLD,
            font_size: FontSize::Px(TITLE_FONT_SIZE),
            weight: FontWeight::BOLD,
        }
        InheritableThemeTextColor(tokens::TEXT_MAIN)
        Children [
            Text(text) ThemedText
        ]
    }
}

fn button(parent: Entity, label: &str) -> impl Scene {
    bsn! {
        ChildOf(parent)
        @FeathersButton {
            @caption: bsn! { Text(label) ThemedText },
            @variant: ButtonVariant::Primary,
        }
        Node {
            min_width: px(160),
        }
        AccessibleLabel(label)
    }
}

/// Goes on to the reward after a won battle.
fn continue_run(_activate: On<Activate>, mut continue_run: MessageWriter<ContinueRunCommand>) {
    continue_run.write(ContinueRunCommand);
}

/// Ends the run after a lost battle.
fn end_run(_activate: On<Activate>, mut end_run: MessageWriter<EndRunCommand>) {
    end_run.write(EndRunCommand);
}

#[cfg(test)]
mod tests {
    use super::{BattleEndContent, continue_run, end_run};
    use crate::battle::test_support::{lose_battle, turns_app, win_battle};
    use crate::battle::{ContinueRunCommand, EndRunCommand, RewardOffered};
    use crate::map::UnloadMapCommand;
    use bevy::ecs::message::Messages;
    use bevy::ui_widgets::Activate;
    use simulation::{BattleOutcome, Run, RunStage};

    #[test]
    fn a_victory_shows_a_continue_button() {
        assert_eq!(
            BattleEndContent {
                title: "Victory",
                button: "Continue",
            },
            BattleEndContent::of(BattleOutcome::Victory)
        );
    }

    #[test]
    fn a_defeat_shows_a_main_menu_button() {
        assert_eq!(
            BattleEndContent {
                title: "Defeat",
                button: "Main menu",
            },
            BattleEndContent::of(BattleOutcome::Defeat)
        );
    }

    #[test]
    fn pressing_main_menu_after_a_defeat_ends_the_run_and_returns_to_the_main_menu() {
        let mut app = turns_app();
        lose_battle(&mut app);
        let button = app.world_mut().spawn_empty().observe(end_run).id();

        app.world_mut().trigger(Activate { entity: button });
        app.update();

        assert!(!app.world().resource::<Messages<EndRunCommand>>().is_empty());
        assert!(app.world().get_resource::<Run>().is_none());
        let unloads = app.world().resource::<Messages<UnloadMapCommand>>();
        assert!(matches!(
            unloads.iter_current_update_messages().next(),
            Some(UnloadMapCommand::UnloadAndReturnToMainMenu)
        ));
    }

    #[test]
    fn pressing_continue_after_a_victory_offers_a_reward_and_opens_the_squad_selection() {
        let mut app = turns_app();
        win_battle(&mut app);
        let button = app.world_mut().spawn_empty().observe(continue_run).id();

        app.world_mut().trigger(Activate { entity: button });
        app.update();

        assert!(
            !app.world()
                .resource::<Messages<ContinueRunCommand>>()
                .is_empty()
        );
        assert!(!app.world().resource::<Messages<RewardOffered>>().is_empty());
        assert_eq!(RunStage::Reward, app.world().resource::<Run>().stage());
        let unloads = app.world().resource::<Messages<UnloadMapCommand>>();
        assert!(matches!(
            unloads.iter_current_update_messages().next(),
            Some(UnloadMapCommand::UnloadAndOpenSquadSelection)
        ));
    }
}
