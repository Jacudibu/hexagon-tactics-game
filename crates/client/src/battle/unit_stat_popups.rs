use crate::AppState;
use crate::battle::unit_selection::{Hovered, Selected};
use crate::battle::unit_sprites::UnitEntity;
use crate::battle::{BattleSystems, UnitsChanged};
use crate::data::{
    SkillManifest, StatusEffectManifest, UnitClassManifest, UnitRaceManifest, WeaponManifest,
};
use crate::unit_description::{
    describe_attacks, describe_battle_stats, describe_kind, describe_level, describe_status_effects,
};
use bevy::ecs::system::SystemParam;
use bevy::feathers::constants::{fonts, size};
use bevy::feathers::font_styles::InheritableFont;
use bevy::feathers::theme::{InheritableThemeTextColor, ThemeBackgroundColor, ThemedText};
use bevy::feathers::tokens;
use bevy::prelude::*;
use bevy::window::PrimaryWindow;
use simulation::{Battle, BattleUnit};

/// The stats of the hovered unit in a popup next to the cursor, and of the selected unit in a panel
/// in the lower left corner. A unit that is both hovered and selected is shown in both. Both show the
/// unit's stats as its status effects change them, and list its active status effects.
///
/// Other features add buttons for the selected unit below its panel, see [SelectedUnitActions].
pub(super) struct UnitStatPopupsPlugin;
impl Plugin for UnitStatPopupsPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(OnEnter(AppState::Battle), selected_unit_panel.spawn());
        app.add_systems(
            Update,
            (update_hover_popup, follow_cursor, update_selected_unit_card)
                .chain()
                .run_if(resource_exists::<Battle>)
                .run_if(in_state(AppState::Battle))
                .after(BattleSystems::Selection),
        );
    }
}

/// Distance between the cursor and the hover popup, in logical pixels.
const CURSOR_OFFSET: f32 = 16.0;

/// Distance between the selected unit's panel and the edges of the screen, in percent of the screen height:
/// just outside the edges where the camera pans, so the camera stays put while the panel is used.
pub(super) const SCREEN_MARGIN: f32 = 1.0;

/// The popup showing the hovered unit's stats.
#[derive(Component, Clone, Default)]
struct HoverPopup;

/// Holds the selected unit's card, above [SelectedUnitActions].
#[derive(Component, Clone, Default)]
struct SelectedUnitCard;

/// Below the selected unit's card: other features put their buttons for the selected unit in here.
#[derive(Component, Clone, Default)]
pub(super) struct SelectedUnitActions;

/// The texts on a unit's card.
struct CardTexts {
    name: String,
    /// What the unit is, and its level.
    kind: String,
    stats: String,
    attacks: String,
    /// Empty if the unit has no status effects.
    status_effects: String,
}

/// What describing units needs.
#[derive(SystemParam)]
struct UnitTexts<'w> {
    classes: Res<'w, UnitClassManifest>,
    races: Res<'w, UnitRaceManifest>,
    weapons: Res<'w, WeaponManifest>,
    skills: Res<'w, SkillManifest>,
    status_effects: Res<'w, StatusEffectManifest>,
}

impl UnitTexts<'_> {
    fn card(&self, battle_unit: &BattleUnit) -> CardTexts {
        let unit = &battle_unit.unit;
        CardTexts {
            name: unit.name.clone(),
            kind: format!(
                "{}\n{}",
                describe_kind(unit, &self.classes.definitions, &self.races.definitions),
                describe_level(unit.level, unit.experience)
            ),
            stats: describe_battle_stats(battle_unit),
            attacks: describe_attacks(unit, &self.weapons.definitions, &self.skills.definitions),
            status_effects: describe_status_effects(battle_unit, &self.status_effects.definitions)
                .unwrap_or_default(),
        }
    }
}

/// The unit shown with `marker`, if any and if it is still part of the battle.
fn marked_unit<'a, T: Component>(
    units: &Query<(Entity, &UnitEntity), With<T>>,
    battle: &'a Battle,
) -> Option<(Entity, &'a BattleUnit)> {
    let (entity, unit) = units.iter().next()?;
    battle
        .unit(unit.unit)
        .map(|battle_unit| (entity, battle_unit))
}

/// Shows the popup of the hovered unit, rebuilt when another unit is hovered or a unit changed, see
/// [UnitsChanged].
#[expect(clippy::too_many_arguments, reason = "a Bevy system")]
fn update_hover_popup(
    mut commands: Commands,
    hovered: Query<(Entity, &UnitEntity), With<Hovered>>,
    popups: Query<Entity, With<HoverPopup>>,
    battle: Res<Battle>,
    mut units_changed: UnitsChanged,
    texts: UnitTexts,
    window: Single<&Window, With<PrimaryWindow>>,
    mut shown: Local<Option<Entity>>,
) {
    let changed = units_changed.any();
    let unit = marked_unit(&hovered, &battle);
    let entity = unit.map(|(entity, _)| entity);
    if entity == *shown && !changed {
        return;
    }
    *shown = entity;

    for popup in &popups {
        commands.entity(popup).despawn();
    }
    if let Some((_, unit)) = unit {
        let cursor = window.cursor_position().unwrap_or_default();
        commands.spawn_scene(hover_popup(&texts.card(unit), cursor + CURSOR_OFFSET));
    }
}

/// Keeps the hover popup next to the cursor, on the side where it fits on the screen.
fn follow_cursor(
    window: Single<&Window, With<PrimaryWindow>>,
    mut popups: Query<(&mut Node, &ComputedNode), With<HoverPopup>>,
) {
    let Some(cursor) = window.cursor_position() else {
        return;
    };

    for (mut node, computed) in &mut popups {
        let popup_size = computed.size() * computed.inverse_scale_factor();
        let position = popup_position(cursor, popup_size, window.size());
        node.left = px(position.x);
        node.top = px(position.y);
    }
}

/// Where a popup of `popup_size` goes: below and right of the cursor, or above or left of it where it
/// would not fit on the screen otherwise.
fn popup_position(cursor: Vec2, popup_size: Vec2, screen_size: Vec2) -> Vec2 {
    let below_right = cursor + CURSOR_OFFSET;
    let above_left = cursor - CURSOR_OFFSET - popup_size;
    let fits = below_right.cmple(screen_size - popup_size);
    Vec2::select(fits, below_right, above_left.max(Vec2::ZERO))
}

/// Shows the card of the selected unit, rebuilt when another unit is selected or a unit changed, see
/// [UnitsChanged].
fn update_selected_unit_card(
    mut commands: Commands,
    selected: Query<(Entity, &UnitEntity), With<Selected>>,
    card_parent: Single<Entity, With<SelectedUnitCard>>,
    battle: Res<Battle>,
    mut units_changed: UnitsChanged,
    texts: UnitTexts,
    mut shown: Local<Option<Entity>>,
) {
    let changed = units_changed.any();
    let unit = marked_unit(&selected, &battle);
    let entity = unit.map(|(entity, _)| entity);
    if entity == *shown && !changed {
        return;
    }
    *shown = entity;

    let parent = card_parent.entity();
    commands.entity(parent).despawn_related::<Children>();
    if let Some((_, unit)) = unit {
        commands.spawn_scene(selected_unit_card(parent, &texts.card(unit)));
    }
}

fn selected_unit_panel() -> impl SceneList {
    bsn! {
        DespawnOnExit<AppState>(AppState::Battle)
        Node {
            position_type: PositionType::Absolute,
            left: vh(SCREEN_MARGIN),
            bottom: vh(SCREEN_MARGIN),
            display: Display::Flex,
            flex_direction: FlexDirection::Column,
            align_items: AlignItems::Start,
            row_gap: px(8),
        }
        Children [
            SelectedUnitCard
            Node
            --
            SelectedUnitActions
            Node {
                display: Display::Flex,
                flex_direction: FlexDirection::Column,
            }
        ]
    }
}

fn selected_unit_card(parent: Entity, texts: &CardTexts) -> impl Scene {
    bsn! {
        @card(texts)
        ChildOf(parent)
    }
}

/// A popup that never blocks picking, so the cursor keeps hovering what is underneath.
fn hover_popup(texts: &CardTexts, position: Vec2) -> impl Scene {
    bsn! {
        HoverPopup
        DespawnOnExit<AppState>(AppState::Battle)
        Node {
            position_type: PositionType::Absolute,
            left: px(position.x),
            top: px(position.y),
        }
        GlobalZIndex(1)
        Pickable {
            should_block_lower: false,
            is_hoverable: false,
        }
        Children [
            @card(texts)
        ]
    }
}

/// A unit's name, what it is and its level on top, its stats next to its weapon and skills below, then its status
/// effects, if it has any.
fn card(texts: &CardTexts) -> impl Scene {
    let CardTexts {
        name,
        kind,
        stats,
        attacks,
        status_effects,
    } = texts;
    let status_effects_display = if status_effects.is_empty() {
        Display::None
    } else {
        Display::Flex
    };

    bsn! {
        Node {
            display: Display::Flex,
            flex_direction: FlexDirection::Column,
            padding: px(12),
            row_gap: px(8),
            border_radius: BorderRadius::all(px(4)),
        }
        ThemeBackgroundColor(tokens::WINDOW_BG)
        Pickable {
            should_block_lower: false,
            is_hoverable: false,
        }
        Children [
            @card_text(name, fonts::BOLD, FontWeight::BOLD, tokens::TEXT_MAIN)
            --
            @card_text(kind, fonts::REGULAR, FontWeight::NORMAL, tokens::TEXT_DIM)
            --
            Node {
                display: Display::Flex,
                flex_direction: FlexDirection::Row,
                column_gap: px(24),
            }
            Pickable {
                should_block_lower: false,
                is_hoverable: false,
            }
            Children [
                @card_text(stats, fonts::REGULAR, FontWeight::NORMAL, tokens::TEXT_MAIN)
                --
                @card_text(attacks, fonts::REGULAR, FontWeight::NORMAL, tokens::TEXT_MAIN)
            ]
            --
            Node {
                display: status_effects_display,
            }
            Pickable {
                should_block_lower: false,
                is_hoverable: false,
            }
            Children [
                @card_text(status_effects, fonts::REGULAR, FontWeight::NORMAL, tokens::TEXT_MAIN)
            ]
        ]
    }
}

fn card_text(
    text: &str,
    font: &'static str,
    weight: FontWeight,
    color: bevy::feathers::theme::ThemeToken,
) -> impl Scene {
    bsn! {
        Node
        InheritableFont {
            font: font,
            font_size: size::MEDIUM_FONT,
            weight: weight,
        }
        InheritableThemeTextColor(color)
        Pickable {
            should_block_lower: false,
            is_hoverable: false,
        }
        Children [
            Text(text) ThemedText
            Pickable {
                should_block_lower: false,
                is_hoverable: false,
            }
        ]
    }
}

#[cfg(test)]
mod tests {
    use super::{CURSOR_OFFSET, popup_position};
    use bevy::prelude::*;

    const SCREEN: Vec2 = Vec2::new(1280.0, 720.0);
    const POPUP: Vec2 = Vec2::new(200.0, 100.0);

    #[test]
    fn popup_goes_below_right_of_the_cursor() {
        let cursor = Vec2::new(100.0, 100.0);

        assert_eq!(
            cursor + CURSOR_OFFSET,
            popup_position(cursor, POPUP, SCREEN)
        );
    }

    #[test]
    fn popup_near_the_lower_right_corner_goes_above_left_of_the_cursor() {
        let cursor = Vec2::new(1200.0, 700.0);

        assert_eq!(
            cursor - CURSOR_OFFSET - POPUP,
            popup_position(cursor, POPUP, SCREEN)
        );
    }

    #[test]
    fn popup_near_the_right_edge_only_flips_horizontally() {
        let cursor = Vec2::new(1200.0, 100.0);

        assert_eq!(
            Vec2::new(1200.0 - CURSOR_OFFSET - POPUP.x, 100.0 + CURSOR_OFFSET),
            popup_position(cursor, POPUP, SCREEN)
        );
    }
}
