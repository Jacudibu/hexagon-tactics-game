use crate::AppState;
use crate::battle::unit_sprites::UnitSprite;
use crate::battle::{BattleSystems, PlaceUnitCommand, RemoveUnitCommand, UnitPlaced};
use crate::data::{UnitClassManifest, UnitRaceManifest};
use crate::map::{OnTileClicked, PlayerSpawnHighlights};
use crate::unit_description::describe_kind;
use bevy::feathers::constants::{fonts, size};
use bevy::feathers::controls::{ButtonVariant, FeathersButton};
use bevy::feathers::font_styles::InheritableFont;
use bevy::feathers::theme::{InheritableThemeTextColor, ThemedText};
use bevy::feathers::tokens;
use bevy::picking::events::PointerClick;
use bevy::picking::pointer::PointerButton;
use bevy::prelude::*;
use bevy::ui::InteractionDisabled;
use bevy::ui_widgets::Activate;
use simulation::{Battle, BattleUnitId, Hex, SpawnSide};

/// Placing the squad: the list of units still to place, the free player spawn positions and the way to battle.
///
/// The player picks a unit from the list, then clicks a free player spawn position to place it.
/// Clicking a placed squad unit, or its tile, takes it off the map again.
pub(super) struct PlacementUiPlugin;
impl Plugin for PlacementUiPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(
            OnEnter(AppState::Battle),
            (
                unit_list_root.spawn(),
                start_battle_root.spawn(),
                init_picked_unit,
            ),
        );
        app.add_systems(OnExit(AppState::Battle), remove_picked_unit);

        app.add_systems(
            Update,
            (
                tile_click_listener.run_if(on_message::<OnTileClicked>),
                sprite_click_listener.run_if(on_message::<PointerClick>),
            )
                .run_if(resource_exists::<Battle>)
                .run_if(in_state(AppState::Battle))
                .before(BattleSystems::Commands),
        );
        app.add_systems(
            Update,
            (
                forget_placed_pick.run_if(on_message::<UnitPlaced>),
                (
                    update_spawn_highlights.run_if(resource_exists_and_changed::<Battle>),
                    rebuild_unit_list,
                    rebuild_start_battle_button.run_if(resource_exists_and_changed::<Battle>),
                ),
            )
                .chain()
                .run_if(resource_exists::<Battle>)
                .run_if(in_state(AppState::Battle))
                .after(BattleSystems::Commands),
        );
    }
}

/// The squad unit picked from the list, which a click on a free player spawn position places.
#[derive(Resource, Default)]
struct PickedUnit(Option<BattleUnitId>);

fn init_picked_unit(mut commands: Commands) {
    commands.init_resource::<PickedUnit>();
}

fn remove_picked_unit(mut commands: Commands) {
    commands.remove_resource::<PickedUnit>();
}

/// Takes a placed squad unit on the clicked tile off the map, or places the picked unit there.
fn tile_click_listener(
    mut clicks: MessageReader<OnTileClicked>,
    battle: Res<Battle>,
    picked: Res<PickedUnit>,
    mut place: MessageWriter<PlaceUnitCommand>,
    mut remove: MessageWriter<RemoveUnitCommand>,
) {
    for click in clicks.read() {
        if let Some(unit) = placed_squad_unit_at(&battle, click.tile) {
            remove.write(RemoveUnitCommand { unit });
        } else if let Some(unit) = picked.0 {
            place.write(PlaceUnitCommand {
                unit,
                hex: click.tile,
            });
        }
    }
}

fn placed_squad_unit_at(battle: &Battle, hex: Hex) -> Option<BattleUnitId> {
    battle
        .unit_at(hex)
        .filter(|unit| is_squad_unit(battle, *unit))
}

fn is_squad_unit(battle: &Battle, unit: BattleUnitId) -> bool {
    battle
        .unit(unit)
        .is_some_and(|unit| unit.side == SpawnSide::Player)
}

/// Takes a clicked squad unit off the map.
fn sprite_click_listener(
    mut clicks: MessageReader<PointerClick>,
    sprites: Query<&UnitSprite>,
    battle: Res<Battle>,
    mut remove: MessageWriter<RemoveUnitCommand>,
) {
    for click in clicks.read() {
        // Right and middle clicks control the camera.
        if click.button != PointerButton::Primary {
            continue;
        }
        let Ok(sprite) = sprites.get(click.entity) else {
            continue;
        };

        if is_squad_unit(&battle, sprite.unit) {
            remove.write(RemoveUnitCommand { unit: sprite.unit });
        }
    }
}

/// Once the picked unit is placed, nothing is picked anymore.
fn forget_placed_pick(mut placed: MessageReader<UnitPlaced>, mut picked: ResMut<PickedUnit>) {
    for placed in placed.read() {
        if picked.0 == Some(placed.unit) {
            picked.0 = None;
        }
    }
}

fn update_spawn_highlights(mut commands: Commands, battle: Res<Battle>) {
    commands.insert_resource(PlayerSpawnHighlights {
        tiles: battle.free_spawn_positions(SpawnSide::Player).collect(),
    });
}

#[derive(Component, Clone, Default)]
struct UnitListRoot;

#[derive(Component, Clone, Default)]
struct StartBattleRoot;

fn unit_list_root() -> impl SceneList {
    bsn! {
        UnitListRoot
        DespawnOnExit<AppState>(AppState::Battle)
        Node {
            display: Display::Flex,
            flex_direction: FlexDirection::Column,
            align_items: AlignItems::Stretch,
            align_self: AlignSelf::Center,
            justify_self: JustifySelf::Start,
            padding: px(8),
            row_gap: px(8),
            max_width: px(240),
        }
    }
}

fn start_battle_root() -> impl SceneList {
    bsn! {
        StartBattleRoot
        DespawnOnExit<AppState>(AppState::Battle)
        Node {
            display: Display::Flex,
            flex_direction: FlexDirection::Column,
            align_self: AlignSelf::End,
            justify_self: JustifySelf::End,
            padding: px(8),
        }
    }
}

fn rebuild_unit_list(
    mut commands: Commands,
    root: Single<Entity, With<UnitListRoot>>,
    battle: Res<Battle>,
    picked: Res<PickedUnit>,
    classes: Res<UnitClassManifest>,
    races: Res<UnitRaceManifest>,
) {
    if !battle.is_changed() && !picked.is_changed() {
        return;
    }

    let root = root.entity();
    commands.entity(root).despawn_related::<Children>();

    let mut unplaced = battle.unplaced_squad_units().peekable();
    if unplaced.peek().is_none() {
        return;
    }

    commands.spawn_scene(heading(root, "Place your units"));
    commands.spawn_scene(hint(
        root,
        "Pick a unit, then click a blue tile\nto place it. Click a placed unit\nto take it back.",
    ));
    for (id, unit) in unplaced {
        let label = format!(
            "{}\n{}",
            unit.unit.name,
            describe_kind(&unit.unit, &classes.definitions, &races.definitions)
        );
        commands.spawn_scene(unit_button(root, id, &label, picked.0 == Some(id)));
    }
}

fn rebuild_start_battle_button(
    mut commands: Commands,
    root: Single<Entity, With<StartBattleRoot>>,
    battle: Res<Battle>,
) {
    let root = root.entity();
    commands.entity(root).despawn_related::<Children>();

    let any_squad_unit_placed = battle
        .placed_units()
        .any(|(unit, _)| is_squad_unit(&battle, unit));
    if any_squad_unit_placed {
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

fn hint(parent: Entity, text: &str) -> impl Scene {
    bsn! {
        ChildOf(parent)
        Node
        InheritableFont {
            font: fonts::REGULAR,
            font_size: size::MEDIUM_FONT,
            weight: FontWeight::NORMAL,
        }
        InheritableThemeTextColor(tokens::TEXT_MAIN)
        Children [
            Text(text) ThemedText
        ]
    }
}

fn unit_button(parent: Entity, unit: BattleUnitId, label: &str, picked: bool) -> impl Scene {
    let variant = if picked {
        ButtonVariant::Primary
    } else {
        ButtonVariant::Normal
    };

    bsn! {
        ChildOf(parent)
        @FeathersButton {
            @caption: bsn! { Text(label) ThemedText },
            @variant: variant,
        }
        Node {
            height: Val::Auto,
            padding: px(8),
            justify_content: JustifyContent::Start,
            border_radius: BorderRadius::all(px(4)),
        }
        AccessibleLabel(label)
        on (move |_activate: On<Activate>, mut picked: ResMut<PickedUnit>| {
            picked.0 = Some(unit);
        })
    }
}

/// Shown once a squad unit is placed. Starting the turns is not possible yet, so it stays disabled.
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
