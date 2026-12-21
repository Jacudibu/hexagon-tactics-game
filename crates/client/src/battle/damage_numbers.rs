use crate::AppState;
use crate::battle::unit_sprites::world_position;
use crate::battle::{BattleSystems, SkillUsed};
use crate::camera::MainCamera;
use bevy::feathers::constants::fonts;
use bevy::feathers::font_styles::InheritableFont;
use bevy::feathers::theme::{InheritableThemeTextColor, ThemedText};
use bevy::feathers::tokens;
use bevy::prelude::*;
use simulation::{Battle, GameMap};

/// Damage dealt by a skill floats up from the unit hit as a number, which never blocks input.
///
/// The number starts [START_HEIGHT] above the unit's tile and rises [RISE] in [DURATION], then vanishes.
pub(super) struct DamageNumbersPlugin;
impl Plugin for DamageNumbersPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(
            Update,
            (
                spawn_damage_numbers.run_if(on_message::<SkillUsed>),
                float_damage_numbers,
            )
                .chain()
                .run_if(resource_exists::<Battle>)
                .run_if(in_state(AppState::Battle))
                .after(BattleSystems::Commands),
        );
    }
}

/// How high above the tile of the unit hit a damage number starts, in meters.
const START_HEIGHT: f32 = 1.25;

/// How far a damage number rises before it vanishes, in meters.
const RISE: f32 = 0.75;

/// How long a damage number is shown, in seconds.
const DURATION: f32 = 1.2;

/// The size of a damage number's text, in logical pixels.
const FONT_SIZE: f32 = 24.0;

/// A number floating up from a unit hit.
#[derive(Component, Debug)]
struct DamageNumber {
    /// Where in the world the number started.
    start: Vec3,
    /// How long the number has been shown, in seconds.
    age: f32,
}

/// How far a damage number shown for `age` seconds has risen, or `None` once it is to vanish.
fn rise_at(age: f32) -> Option<f32> {
    (age < DURATION).then(|| RISE * (age / DURATION).max(0.0))
}

/// Spawns a damage number over every unit a skill dealt damage to, hidden until it is positioned on the
/// screen.
fn spawn_damage_numbers(
    mut commands: Commands,
    mut used: MessageReader<SkillUsed>,
    battle: Res<Battle>,
    map: Res<GameMap>,
) {
    let damaging_hits = used
        .read()
        .flat_map(|used| &used.hits)
        .filter(|hit| hit.damage > 0);
    for hit in damaging_hits {
        let Some(hex) = battle.position(hit.unit) else {
            continue;
        };
        let start = world_position(&map, hex) + Vec3::Y * START_HEIGHT;
        commands
            .spawn_scene(damage_number(hit.damage))
            .insert(DamageNumber { start, age: 0.0 });
    }
}

fn damage_number(damage: u32) -> impl Scene {
    let text = damage.to_string();
    bsn! {
        DespawnOnExit<AppState>(AppState::Battle)
        Node {
            position_type: PositionType::Absolute,
        }
        Visibility::Hidden
        GlobalZIndex(2)
        Pickable {
            should_block_lower: false,
            is_hoverable: false,
        }
        InheritableFont {
            font: fonts::BOLD,
            font_size: FontSize::Px(FONT_SIZE),
            weight: FontWeight::BOLD,
        }
        InheritableThemeTextColor(tokens::TEXT_MAIN)
        Children [
            Text(text) ThemedText
            TextShadow
            Pickable {
                should_block_lower: false,
                is_hoverable: false,
            }
        ]
    }
}

/// Moves the damage numbers up, centered over where they are in the world, and despawns them once their
/// time is up. A number whose position is not on the screen is hidden.
fn float_damage_numbers(
    mut commands: Commands,
    time: Res<Time>,
    camera: Single<(&Camera, &GlobalTransform), With<MainCamera>>,
    mut numbers: Query<(
        Entity,
        &mut DamageNumber,
        &mut Node,
        &ComputedNode,
        &mut Visibility,
    )>,
) {
    let (camera, camera_transform) = *camera;
    for (entity, mut number, mut node, computed, mut visibility) in &mut numbers {
        number.age += time.delta_secs();
        let Some(rise) = rise_at(number.age) else {
            commands.entity(entity).despawn();
            continue;
        };

        let position = number.start + Vec3::Y * rise;
        match camera.world_to_viewport(camera_transform, position) {
            Ok(on_screen) => {
                let size = computed.size() * computed.inverse_scale_factor();
                node.left = px(on_screen.x - size.x / 2.0);
                node.top = px(on_screen.y - size.y / 2.0);
                // The size is known once the text was laid out.
                *visibility = if size == Vec2::ZERO {
                    Visibility::Hidden
                } else {
                    Visibility::Inherited
                };
            }
            Err(_) => *visibility = Visibility::Hidden,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{DURATION, RISE, rise_at};

    #[test]
    fn a_damage_number_rises_steadily_and_vanishes_after_its_duration() {
        assert_eq!(Some(0.0), rise_at(0.0));
        assert_eq!(Some(RISE / 2.0), rise_at(DURATION / 2.0));
        assert_eq!(None, rise_at(DURATION));
    }
}
