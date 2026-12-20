use crate::AppState;
use crate::battle::BattleSystems;
use crate::camera::MainCamera;
use crate::data::{MonsterManifest, UnitClassManifest, UnitVisuals};
use crate::map::{HEX_LAYOUT, calculate_tile_height};
use bevy::prelude::*;
use simulation::{Battle, BattleUnitId, GameMap, Hex, Unit, UnitKind};
use std::collections::HashSet;

/// Shows every placed unit of the [Battle] as a billboard sprite standing on its tile.
///
/// Unit entities are spawned, moved and despawned to match the [Battle] whenever it changes.
pub(super) struct UnitSpritesPlugin;
impl Plugin for UnitSpritesPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Startup, create_sprite_mesh);
        app.add_systems(
            Update,
            (
                sync_unit_entities
                    .run_if(resource_exists_and_changed::<Battle>)
                    .after(BattleSystems::Commands),
                fit_sprites_to_images,
                face_camera,
            )
                .chain()
                .run_if(in_state(AppState::Battle)),
        );
    }
}

/// How many sprite pixels span one meter in the world.
const PIXELS_PER_METER: f32 = 16.0;

/// A placed unit of the [Battle], standing on its tile.
#[derive(Component, Debug)]
pub struct UnitEntity {
    pub unit: BattleUnitId,
}

/// The sprite of a [UnitEntity], a child of it. Clicking it counts as clicking the unit.
#[derive(Component, Debug)]
pub struct UnitSprite {
    pub unit: BattleUnitId,
}

/// A sprite whose image is not loaded yet, so its size is not known. It stays hidden until then.
#[derive(Component)]
struct PendingSpriteSize(Handle<Image>);

/// A quad of one by one meter, standing upright on the middle of its bottom edge.
#[derive(Resource)]
struct SpriteMesh(Handle<Mesh>);

fn create_sprite_mesh(mut commands: Commands, mut meshes: ResMut<Assets<Mesh>>) {
    let mesh = Mesh::from(Rectangle::new(1.0, 1.0)).translated_by(Vec3::new(0.0, 0.5, 0.0));
    commands.insert_resource(SpriteMesh(meshes.add(mesh)));
}

fn sync_unit_entities(
    mut commands: Commands,
    battle: Res<Battle>,
    map: Res<GameMap>,
    mut unit_entities: Query<(Entity, &UnitEntity, &mut Transform)>,
    classes: Res<UnitClassManifest>,
    monsters: Res<MonsterManifest>,
    mesh: Res<SpriteMesh>,
) {
    let mut shown = HashSet::new();
    for (entity, unit_entity, mut transform) in &mut unit_entities {
        match battle.position(unit_entity.unit) {
            Some(hex) => {
                transform.translation = world_position(&map, hex);
                shown.insert(unit_entity.unit);
            }
            None => commands.entity(entity).despawn(),
        }
    }

    for (id, hex) in battle.placed_units() {
        if shown.contains(&id) {
            continue;
        }
        let Some(unit) = battle.unit(id) else {
            continue;
        };
        let Some(visuals) = visuals(&unit.unit, &classes, &monsters) else {
            error!("Unable to find the sprite of {}", unit.unit.name);
            continue;
        };

        commands.spawn((
            Name::new(unit.unit.name.clone()),
            UnitEntity { unit: id },
            Transform::from_translation(world_position(&map, hex)),
            Visibility::default(),
            DespawnOnExit(AppState::Battle),
            children![(
                Name::new("Sprite"),
                UnitSprite { unit: id },
                PendingSpriteSize(visuals.sprite.clone()),
                Mesh3d(mesh.0.clone()),
                MeshMaterial3d(visuals.material.clone()),
                Transform::default(),
                Visibility::Hidden,
                Pickable::default(),
            )],
        ));
    }
}

/// The visuals of a unit's class, or of its monster.
fn visuals<'a>(
    unit: &Unit,
    classes: &'a UnitClassManifest,
    monsters: &'a MonsterManifest,
) -> Option<&'a UnitVisuals> {
    match unit.kind {
        UnitKind::Humanoid { class, .. } => classes.visuals.get(&class),
        UnitKind::Monster(monster) => monsters.visuals.get(&monster),
    }
}

/// The middle of the top of the tile at `hex`.
fn world_position(map: &GameMap, hex: Hex) -> Vec3 {
    let position = HEX_LAYOUT.hex_to_world_pos(hex);
    let height = map.get_tile(hex).map_or_else(
        || {
            error!("Unable to find the tile {hex:?} a unit stands on");
            0.0
        },
        |tile| calculate_tile_height(tile.height),
    );

    Vec3::new(position.x, height, position.y)
}

/// Scales each sprite to the size of its image once the image is loaded, and shows it.
fn fit_sprites_to_images(
    mut commands: Commands,
    mut sprites: Query<(Entity, &PendingSpriteSize, &mut Transform, &mut Visibility)>,
    images: Res<Assets<Image>>,
) {
    for (entity, pending, mut transform, mut visibility) in &mut sprites {
        let Some(image) = images.get(&pending.0) else {
            continue;
        };

        let size = image.size_f32() / PIXELS_PER_METER;
        transform.scale = Vec3::new(size.x, size.y, 1.0);
        *visibility = Visibility::Inherited;
        commands.entity(entity).remove::<PendingSpriteSize>();
    }
}

/// Turns every sprite around the vertical axis to face the camera, so they stay upright on their tiles.
fn face_camera(
    camera: Single<&GlobalTransform, With<MainCamera>>,
    mut sprites: Query<&mut Transform, With<UnitSprite>>,
) {
    let towards_camera = -camera.forward();
    let rotation = Quat::from_rotation_y(towards_camera.x.atan2(towards_camera.z));

    for mut transform in &mut sprites {
        transform.rotation = rotation;
    }
}
