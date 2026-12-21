use crate::AppState;
use crate::battle::unit_sprites::{UnitEntities, UnitEntity, UnitSprite, UnitSpriteRef};
use crate::battle::{
    BattleStarted, BattleSystems, SkillUsed, StatusEffectApplied, StatusEffectEnded, UnitPlaced,
};
use bevy::ecs::schedule::ScheduleConfigs;
use bevy::ecs::system::{ScheduleSystem, SystemParam};
use bevy::light::NotShadowCaster;
use bevy::prelude::*;
use simulation::{Battle, BattleUnitId};
use std::collections::HashSet;

/// A living unit with active status effects has a small golden gem floating above its sprite. Which
/// status effects it has is shown in its popup and panel.
///
/// Markers are only updated for the units whose status effects or life a result message reports changed.
pub(super) struct StatusEffectMarkersPlugin;
impl Plugin for StatusEffectMarkersPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Startup, create_marker_assets);
        app.add_systems(
            Update,
            status_effect_marker_systems().run_if(in_state(AppState::Battle)),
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

/// Updates the markers once the unit entities are in step with the [Battle], then keeps them above the
/// sprites.
fn status_effect_marker_systems() -> ScheduleConfigs<ScheduleSystem> {
    (
        update_status_effect_markers
            .run_if(
                on_message::<BattleStarted>
                    .or_eager(on_message::<UnitPlaced>)
                    .or_eager(on_message::<StatusEffectApplied>)
                    .or_eager(on_message::<StatusEffectEnded>)
                    .or_eager(on_message::<SkillUsed>),
            )
            .run_if(resource_exists::<Battle>)
            .after(BattleSystems::UnitEntities),
        float_above_sprites,
    )
        .chain()
        .into_configs()
}

/// The result messages that can change whether a unit should have a marker.
#[derive(SystemParam)]
struct MarkerChanges<'w, 's> {
    started: MessageReader<'w, 's, BattleStarted>,
    placed: MessageReader<'w, 's, UnitPlaced>,
    applied: MessageReader<'w, 's, StatusEffectApplied>,
    ended: MessageReader<'w, 's, StatusEffectEnded>,
    used: MessageReader<'w, 's, SkillUsed>,
}

impl MarkerChanges<'_, '_> {
    /// The units whose status effects or life changed: all placed units at the start of the battle, units
    /// placed since, and every unit that gained or lost a status effect or died.
    fn units(&mut self, battle: &Battle) -> HashSet<BattleUnitId> {
        let mut units = HashSet::new();
        if self.started.read().count() > 0 {
            units.extend(battle.placed_units().map(|(unit, _)| unit));
        }
        units.extend(self.placed.read().map(|placed| placed.unit));
        units.extend(self.applied.read().map(|applied| applied.unit));
        units.extend(self.ended.read().map(|ended| ended.unit));
        // Dead units lose their marker, whatever status effects they had.
        units.extend(
            self.used
                .read()
                .flat_map(|used| &used.hits)
                .filter(|hit| hit.died)
                .map(|hit| hit.unit),
        );
        units
    }
}

/// Gives the units reported by [MarkerChanges] a marker if they live and have active status effects, and
/// takes it from them otherwise.
fn update_status_effect_markers(
    mut commands: Commands,
    mut changes: MarkerChanges,
    battle: Res<Battle>,
    assets: Res<StatusEffectMarkerAssets>,
    unit_entities: Res<UnitEntities>,
    markers: Query<Option<&StatusEffectMarkerRef>, With<UnitEntity>>,
) {
    for unit in changes.units(&battle) {
        let Some(entity) = unit_entities.get(unit) else {
            continue;
        };
        let Ok(marker) = markers.get(entity) else {
            continue;
        };
        let wanted = battle
            .unit(unit)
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
        status_effect_marker_systems,
    };
    use crate::battle::test_support::{AIM, AIM_EFFECT, MELEE_ATTACK, enemy_positions, turns_app};
    use crate::battle::unit_sprites::UnitEntity;
    use crate::battle::{MoveUnitCommand, StatusEffectEnded, UseSkillCommand};
    use bevy::ecs::message::Messages;
    use bevy::prelude::*;
    use simulation::{Battle, BattleUnitId, GameMap};

    /// A battle in the active squad unit's turn, with an entity for every placed unit and markers kept up
    /// to date.
    fn app() -> App {
        let mut app = turns_app();
        app.insert_resource(StatusEffectMarkerAssets {
            mesh: Handle::default(),
            material: Handle::default(),
        });
        app.add_systems(Update, status_effect_marker_systems());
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
    fn moving_takes_the_marker_of_a_unit_whose_aim_it_breaks() {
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
        let battle = app.world().resource::<Battle>();
        let to = battle.reachable_tiles(app.world().resource::<GameMap>(), unit)[0].hex;

        app.world_mut().write_message(MoveUnitCommand { unit, to });
        app.update();

        assert!(marked(&mut app).is_empty());
        let ended = app.world().resource::<Messages<StatusEffectEnded>>();
        let ended: Vec<_> = ended
            .iter_current_update_messages()
            .map(|ended| (ended.unit, ended.status_effect))
            .collect();
        assert_eq!(vec![(unit, AIM_EFFECT)], ended);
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
