use crate::AppState;
use crate::battle::BattleSystems;
use crate::battle::unit_sprites::{UnitEntity, UnitSprite, UnitSpriteRef};
use bevy::light::NotShadowCaster;
use bevy::prelude::*;
use simulation::Battle;

/// A living unit with active status effects has a small golden gem floating above its sprite. Which
/// status effects it has is shown in its popup and panel.
pub(super) struct StatusEffectMarkersPlugin;
impl Plugin for StatusEffectMarkersPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Startup, create_marker_assets);
        app.add_systems(
            Update,
            (
                update_status_effect_markers
                    .run_if(resource_exists_and_changed::<Battle>)
                    .after(BattleSystems::UnitEntities),
                float_above_sprites,
            )
                .chain()
                .run_if(in_state(AppState::Battle)),
        );
    }
}

/// The radius of a [StatusEffectMarker], in meters.
const MARKER_RADIUS: f32 = 0.09;

/// How far a [StatusEffectMarker]'s center floats above the top of its unit's sprite, in meters.
const MARKER_GAP: f32 = 0.12;

/// The gem above a unit with active status effects, a child of its [UnitEntity].
/// [StatusEffectMarkerOf] links it to its unit.
#[derive(Component, Debug)]
pub(super) struct StatusEffectMarker;

/// Links a [StatusEffectMarker] to the [UnitEntity] it floats above. The unit finds its marker through
/// [StatusEffectMarkerRef].
#[derive(Component, Debug)]
#[relationship(relationship_target = StatusEffectMarkerRef)]
pub(super) struct StatusEffectMarkerOf(pub Entity);

/// The [StatusEffectMarker] of a [UnitEntity], kept up to date by [StatusEffectMarkerOf]. Only units
/// with a marker have it.
#[derive(Component, Debug)]
#[relationship_target(relationship = StatusEffectMarkerOf)]
pub(super) struct StatusEffectMarkerRef(Entity);

impl StatusEffectMarkerRef {
    #[must_use]
    pub(super) fn marker(&self) -> Entity {
        self.0
    }
}

/// The mesh and the material of every [StatusEffectMarker].
#[derive(Resource)]
pub(super) struct StatusEffectMarkerAssets {
    mesh: Handle<Mesh>,
    material: Handle<StandardMaterial>,
}

fn create_marker_assets(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let mesh = Sphere::new(MARKER_RADIUS)
        .mesh()
        .ico(1)
        .unwrap_or_else(|_| Sphere::new(MARKER_RADIUS).mesh().build());
    commands.insert_resource(StatusEffectMarkerAssets {
        mesh: meshes.add(mesh),
        material: materials.add(StandardMaterial {
            base_color: Color::srgb(1.0, 0.8, 0.2),
            unlit: true,
            ..default()
        }),
    });
}

/// Gives every living unit with active status effects a marker, and takes it from every other unit.
fn update_status_effect_markers(
    mut commands: Commands,
    battle: Res<Battle>,
    assets: Res<StatusEffectMarkerAssets>,
    units: Query<(Entity, &UnitEntity, Option<&StatusEffectMarkerRef>)>,
) {
    for (entity, unit_entity, marker) in &units {
        let wanted = battle
            .unit(unit_entity.unit)
            .is_some_and(|unit| unit.is_alive() && !unit.status_effects().is_empty());
        match (wanted, marker) {
            (true, None) => {
                commands.entity(entity).with_child((
                    Name::new("Status Effect Marker"),
                    StatusEffectMarker,
                    StatusEffectMarkerOf(entity),
                    Mesh3d(assets.mesh.clone()),
                    MeshMaterial3d(assets.material.clone()),
                    Transform::default(),
                    NotShadowCaster,
                    Pickable::IGNORE,
                ));
            }
            (false, Some(marker)) => {
                commands.entity(marker.marker()).despawn();
            }
            _ => {}
        }
    }
}

/// Keeps every marker just above the top of its unit's sprite, which is only known once the sprite's
/// image is loaded.
fn float_above_sprites(
    units: Query<(&UnitSpriteRef, &StatusEffectMarkerRef)>,
    sprites: Query<&Transform, (With<UnitSprite>, Without<StatusEffectMarker>)>,
    mut markers: Query<&mut Transform, With<StatusEffectMarker>>,
) {
    for (sprite, marker) in &units {
        let Ok(sprite) = sprites.get(sprite.sprite()) else {
            continue;
        };
        let height = sprite.translation.y + sprite.scale.y + MARKER_GAP;
        if let Ok(mut marker) = markers.get_mut(marker.marker())
            && marker.translation.y != height
        {
            marker.translation.y = height;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{
        StatusEffectMarkerAssets, StatusEffectMarkerOf, StatusEffectMarkerRef,
        update_status_effect_markers,
    };
    use crate::battle::test_support::{AIM, MELEE_ATTACK, enemy_positions, turns_app};
    use crate::battle::unit_sprites::UnitEntity;
    use crate::battle::{BattleSystems, UseSkillCommand};
    use bevy::prelude::*;
    use simulation::{Battle, BattleUnitId};

    /// A battle in the active squad unit's turn, with an entity for every placed unit and markers kept up
    /// to date.
    fn app() -> App {
        let mut app = turns_app();
        app.insert_resource(StatusEffectMarkerAssets {
            mesh: Handle::default(),
            material: Handle::default(),
        });
        app.add_systems(
            Update,
            update_status_effect_markers
                .run_if(resource_exists_and_changed::<Battle>)
                .after(BattleSystems::UnitEntities),
        );
        let units: Vec<BattleUnitId> = app
            .world()
            .resource::<Battle>()
            .placed_units()
            .map(|(unit, _)| unit)
            .collect();
        for unit in units {
            app.world_mut().spawn(UnitEntity { unit });
        }
        app.update();
        app
    }

    /// The units with a marker.
    fn marked(app: &mut App) -> Vec<BattleUnitId> {
        let mut query = app.world_mut().query::<&StatusEffectMarkerOf>();
        let units: Vec<Entity> = query.iter(app.world()).map(|marker| marker.0).collect();
        units
            .into_iter()
            .map(|unit| app.world().get::<UnitEntity>(unit).unwrap().unit)
            .collect()
    }

    fn active(app: &App) -> BattleUnitId {
        app.world().resource::<Battle>().active_turn().unwrap().unit
    }

    #[test]
    fn units_without_status_effects_have_no_marker() {
        let mut app = app();

        assert!(marked(&mut app).is_empty());
    }

    #[test]
    fn a_unit_gets_a_marker_while_it_has_status_effects() {
        let mut app = app();
        let unit = active(&app);
        let own_tile = app.world().resource::<Battle>().position(unit).unwrap();

        app.world_mut().write_message(UseSkillCommand {
            unit,
            skill: AIM,
            target: own_tile,
        });
        app.update();
        assert_eq!(vec![unit], marked(&mut app));

        // Attacking consumes the aim.
        let enemy = enemy_positions(&app)[0];
        app.world_mut().write_message(UseSkillCommand {
            unit,
            skill: MELEE_ATTACK,
            target: enemy,
        });
        app.update();
        assert!(marked(&mut app).is_empty());
        let mut linked = app
            .world_mut()
            .query_filtered::<(), With<StatusEffectMarkerRef>>();
        assert_eq!(0, linked.iter(app.world()).count());
    }
}
