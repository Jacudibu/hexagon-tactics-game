use crate::AppState;
use crate::battle::unit_selection::UnitProxy;
use crate::battle::unit_sprites::{team_color, unit_visuals};
use crate::battle::unit_stat_popups::SCREEN_MARGIN;
use crate::battle::{BattleSystems, turns_may_have_changed};
use crate::data::{MonsterManifest, UnitClassManifest};
use bevy::feathers::controls::{ButtonVariant, FeathersButton};
use bevy::feathers::theme::ThemedText;
use bevy::prelude::*;
use simulation::Battle;

/// The next [TURN_ORDER_BAR_ENTRIES] turns in a bar at the top center of the screen, starting with the
/// active unit. Fast units can appear more than once.
///
/// Each entry shows its unit's sprite and name, framed in the color of its team. Entries stand in for
/// their units: hovering one hovers its unit and clicking one selects it.
pub(super) struct TurnOrderBarPlugin;
impl Plugin for TurnOrderBarPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(OnEnter(AppState::Battle), turn_order_bar_root.spawn());
        app.add_systems(
            Update,
            rebuild_turn_order_bar
                .run_if(turns_may_have_changed())
                .run_if(resource_exists::<Battle>)
                .run_if(in_state(AppState::Battle))
                .after(BattleSystems::Commands),
        );
    }
}

/// How many turns the bar shows.
const TURN_ORDER_BAR_ENTRIES: usize = 8;

/// How many screen pixels show one pixel of a unit's sprite in the bar.
const SPRITE_SCALE: f32 = 2.0;

#[derive(Component, Clone, Default)]
struct TurnOrderBarRoot;

/// A row as wide as the screen, which only its entries block picking in.
fn turn_order_bar_root() -> impl SceneList {
    bsn! {
        TurnOrderBarRoot
        DespawnOnExit<AppState>(AppState::Battle)
        Node {
            position_type: PositionType::Absolute,
            top: vh(SCREEN_MARGIN),
            left: px(0),
            right: px(0),
            display: Display::Flex,
            flex_direction: FlexDirection::Row,
            justify_content: JustifyContent::Center,
            align_items: AlignItems::Stretch,
            column_gap: px(6),
        }
        Pickable {
            should_block_lower: false,
            is_hoverable: false,
        }
    }
}

fn rebuild_turn_order_bar(
    mut commands: Commands,
    root: Single<Entity, With<TurnOrderBarRoot>>,
    battle: Res<Battle>,
    classes: Res<UnitClassManifest>,
    monsters: Res<MonsterManifest>,
    images: Res<Assets<Image>>,
) {
    let root = root.entity();
    commands.entity(root).despawn_related::<Children>();

    for (index, unit) in battle
        .upcoming_turns(TURN_ORDER_BAR_ENTRIES)
        .into_iter()
        .enumerate()
    {
        let Some(battle_unit) = battle.unit(unit) else {
            continue;
        };
        let Some(visuals) = unit_visuals(&battle_unit.unit, &classes, &monsters) else {
            error!("Unable to find the sprite of {}", battle_unit.unit.name);
            continue;
        };
        // The sprites are loaded before the battle starts. Until then, an image shows at its own size.
        let size = images
            .get(&visuals.alive.sprite)
            .map(|image| image.size_f32() * SPRITE_SCALE);

        let entry = EntryContent {
            sprite: visuals.alive.sprite.clone(),
            sprite_size: size,
            name: battle_unit.unit.name.clone(),
            color: team_color(battle_unit.team),
            active: index == 0,
        };
        let entity = commands.spawn_scene(entry.scene(root)).id();
        commands.entity(entity).insert(UnitProxy { unit });
    }
}

/// What an entry of the bar shows.
struct EntryContent {
    sprite: Handle<Image>,
    sprite_size: Option<Vec2>,
    name: String,
    color: Color,
    /// The first entry is the active unit's turn and stands out.
    active: bool,
}

impl EntryContent {
    /// The sprite above the name, both at the bottom of a frame in the team's color.
    fn scene(self, parent: Entity) -> impl Scene {
        let Self {
            sprite,
            sprite_size,
            name,
            color,
            active,
        } = self;
        let variant = if active {
            ButtonVariant::Primary
        } else {
            ButtonVariant::Normal
        };
        let label = name.clone();
        let (width, height) =
            sprite_size.map_or((Val::Auto, Val::Auto), |size| (px(size.x), px(size.y)));

        bsn! {
            ChildOf(parent)
            @FeathersButton {
                @caption: bsn_list! {
                    Node {
                        width: width,
                        height: height,
                    }
                    ImageNode {
                        image: sprite,
                    }
                    --
                    Text(label) ThemedText
                },
                @variant: variant,
            }
            Node {
                flex_direction: FlexDirection::Column,
                justify_content: JustifyContent::End,
                align_items: AlignItems::Center,
                height: Val::Auto,
                min_width: px(64),
                padding: px(6),
                row_gap: px(4),
                border: px(2),
                border_radius: BorderRadius::all(px(4)),
            }
            BorderColor::all(color)
            AccessibleLabel(name)
        }
    }
}
