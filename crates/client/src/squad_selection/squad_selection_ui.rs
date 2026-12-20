use crate::AppState;
use crate::data::{UnitClassManifest, UnitRaceManifest};
use crate::squad_selection::{PickUnitCommand, SquadSelectionSystems, UnitPicked};
use bevy::feathers::constants::{fonts, size};
use bevy::feathers::controls::{ButtonVariant, FeathersButton};
use bevy::feathers::font_styles::InheritableFont;
use bevy::feathers::theme::{InheritableThemeTextColor, ThemedText};
use bevy::feathers::tokens;
use bevy::prelude::*;
use bevy::ui::InteractionDisabled;
use bevy::ui_widgets::Activate;
use simulation::{Definitions, Run, STARTING_SQUAD_SIZE, Unit, UnitClass, UnitKind, UnitRace};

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

/// Shown once the squad is full. Starting a battle is not possible yet, so it stays disabled.
fn start_battle_button(parent: Entity) -> impl Scene {
    bsn! {
        ChildOf(parent)
        @FeathersButton {
            @caption: bsn! { Text("Start battle") ThemedText },
            @variant: ButtonVariant::Primary,
        }
        AccessibleLabel("Start battle")
        InteractionDisabled
    }
}

/// The text on a unit's card: its name, what it is and its stats.
fn describe_unit(
    unit: &Unit,
    classes: &Definitions<UnitClass>,
    races: &Definitions<UnitRace>,
) -> String {
    let stats = &unit.stats;
    let kind = match unit.kind {
        UnitKind::Humanoid { class, race, .. } => {
            let class = classes.get(class).map_or("?", |class| class.name.as_str());
            let race = races.get(race).map_or("?", |race| race.name.as_str());
            format!("{class}, {race}")
        }
        UnitKind::Monster(_) => "Monster".to_string(),
    };

    format!(
        "{}\n{kind}\n\nHealth {}\nMana {}\nMovement {}\nJump {}\nStrength {}\nSpeed {}",
        unit.name,
        stats.max_health,
        stats.max_mana,
        stats.movement,
        stats.jump,
        stats.strength,
        stats.speed,
    )
}

#[cfg(test)]
mod tests {
    use super::describe_unit;
    use simulation::{BaseStats, Definitions, Id, Unit, UnitClass, UnitRace, Weapon};

    fn stats(health: i32, speed: i32) -> BaseStats {
        BaseStats {
            health,
            mana: 0,
            movement: 1,
            jump: 1,
            strength: 0,
            speed,
        }
    }

    #[test]
    fn unit_description_shows_name_class_race_and_stats() {
        let classes = Definitions::from_iter([(
            Id::from_name("Knight"),
            UnitClass {
                name: "Knight".to_string(),
                description: String::new(),
                base_stats: stats(10, 2),
                starting_weapon: Id::from_name("Sword"),
                starting_skills: Vec::new(),
            },
        )]);
        let races = Definitions::from_iter([(
            Id::from_name("birb"),
            UnitRace {
                name: "birb".to_string(),
                description: String::new(),
                base_stats: stats(5, 3),
                names: Vec::new(),
            },
        )]);
        let weapons = Definitions::from_iter([(
            Id::from_name("Sword"),
            Weapon {
                name: "Sword".to_string(),
                description: String::new(),
                base_stats: stats(0, 0),
                base_attack: 1,
                basic_attack: Id::from_name("Melee Attack"),
            },
        )]);
        let unit = Unit::new_humanoid(
            "Pip".to_string(),
            Id::from_name("Knight"),
            classes.get(Id::from_name("Knight")).unwrap(),
            Id::from_name("birb"),
            races.get(Id::from_name("birb")).unwrap(),
            &weapons,
        )
        .unwrap();

        assert_eq!(
            "Pip\nKnight, birb\n\nHealth 15\nMana 0\nMovement 3\nJump 3\nStrength 0\nSpeed 5",
            describe_unit(&unit, &classes, &races)
        );
    }
}
