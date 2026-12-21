use crate::AppState;
use crate::battle::StartBattleCommand;
use crate::data::{UnitClassManifest, UnitRaceManifest};
use crate::squad_selection::{PickUnitCommand, SquadSelectionSystems, UnitPicked};
use crate::unit_description::describe_unit;
use bevy::feathers::constants::{fonts, size};
use bevy::feathers::controls::{ButtonVariant, FeathersButton};
use bevy::feathers::font_styles::InheritableFont;
use bevy::feathers::theme::{InheritableThemeTextColor, ThemedText};
use bevy::feathers::tokens;
use bevy::prelude::*;
use bevy::ui_widgets::Activate;
use simulation::{Run, STARTING_SQUAD_SIZE, Unit};

/// The squad selection screen: the offered units, the squad and, once it is full, the way to battle.
///
/// The screen is rebuilt from the [Run] whenever a unit was picked.
pub struct SquadSelectionUiPlugin;
impl Plugin for SquadSelectionUiPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(
            OnEnter(AppState::SquadSelection),
            (screen_root.spawn(), rebuild_screen).chain(),
        );
        app.add_systems(
            Update,
            rebuild_screen
                .run_if(on_message::<UnitPicked>)
                .run_if(in_state(AppState::SquadSelection))
                .after(SquadSelectionSystems::Commands),
        );
    }
}

/// Width of a unit card, so offered and picked units line up.
const CARD_WIDTH: f32 = 200.0;

#[derive(Component, Clone, Default)]
struct SquadSelectionRoot;

fn screen_root() -> impl SceneList {
    bsn! {
        SquadSelectionRoot
        DespawnOnExit<AppState>(AppState::SquadSelection)
        Node {
            width: percent(100),
            height: percent(100),
            display: Display::Flex,
            flex_direction: FlexDirection::Column,
            align_items: AlignItems::Center,
            justify_content: JustifyContent::Center,
            padding: px(16),
            row_gap: px(16),
        }
    }
}

fn rebuild_screen(
    mut commands: Commands,
    root: Single<Entity, With<SquadSelectionRoot>>,
    run: Res<Run>,
    classes: Res<UnitClassManifest>,
    races: Res<UnitRaceManifest>,
) {
    let root = root.entity();
    commands.entity(root).despawn_related::<Children>();

    let describe = |unit: &Unit| describe_unit(unit, &classes.definitions, &races.definitions);

    if let Some(offer) = run.offer() {
        commands.spawn_scene(heading(root, "Pick a unit"));
        let row = commands.spawn_scene(card_row(root)).id();
        for (index, unit) in offer.iter().enumerate() {
            commands.spawn_scene(offered_unit_button(row, index, &describe(unit)));
        }
    }

    let squad_heading = format!("Squad ({}/{STARTING_SQUAD_SIZE})", run.squad().len());
    commands.spawn_scene(heading(root, &squad_heading));
    let row = commands.spawn_scene(card_row(root)).id();
    for unit in run.squad() {
        commands.spawn_scene(squad_unit_card(row, &describe(unit)));
    }

    if run.is_squad_full() {
        commands.spawn_scene(start_battle_button(root));
    }
}

fn heading(parent: Entity, text: &str) -> impl Scene {
    bsn! {
        ChildOf(parent)
        Node
        InheritableFont {
            font: fonts::BOLD,
            font_size: size::HEADER_FONT,
            weight: FontWeight::BOLD,
        }
        InheritableThemeTextColor(tokens::TEXT_MAIN)
        Children [
            Text(text) ThemedText
        ]
    }
}

fn card_row(parent: Entity) -> impl Scene {
    bsn! {
        ChildOf(parent)
        Node {
            display: Display::Flex,
            flex_direction: FlexDirection::Row,
            column_gap: px(16),
            min_height: px(120),
        }
    }
}

fn offered_unit_button(parent: Entity, index: usize, description: &str) -> impl Scene {
    bsn! {
        ChildOf(parent)
        @FeathersButton {
            @caption: bsn! { Text(description) ThemedText },
        }
        Node {
            width: px(CARD_WIDTH),
            height: Val::Auto,
            padding: px(12),
            justify_content: JustifyContent::Start,
            border_radius: BorderRadius::all(px(4)),
        }
        AccessibleLabel(description)
        on (move |_activate: On<Activate>, mut writer: MessageWriter<PickUnitCommand>| {
            writer.write(PickUnitCommand { index });
        })
    }
}

fn squad_unit_card(parent: Entity, description: &str) -> impl Scene {
    bsn! {
        ChildOf(parent)
        Node {
            width: px(CARD_WIDTH),
            padding: px(12),
            border: px(1),
            border_radius: BorderRadius::all(px(4)),
        }
        BorderColor::all(Color::srgb(0.5, 0.5, 0.5))
        InheritableFont {
            font: fonts::REGULAR,
            font_size: size::MEDIUM_FONT,
            weight: FontWeight::NORMAL,
        }
        InheritableThemeTextColor(tokens::TEXT_MAIN)
        Children [
            Text(description) ThemedText
        ]
    }
}

/// Shown once the squad is full.
fn start_battle_button(parent: Entity) -> impl Scene {
    bsn! {
        ChildOf(parent)
        @FeathersButton {
            @caption: bsn! { Text("Start battle") ThemedText },
            @variant: ButtonVariant::Primary,
        }
        AccessibleLabel("Start battle")
        on (|_activate: On<Activate>, mut writer: MessageWriter<StartBattleCommand>| {
            writer.write(StartBattleCommand);
        })
    }
}
