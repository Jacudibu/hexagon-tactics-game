use crate::AppState;
use crate::battle::BattleSystems;
use crate::battle::unit_selection::{Hovered, Selected};
use crate::camera::MainCamera;
use crate::data::{MonsterManifest, UnitClassManifest, UnitVisuals};
use crate::map::{HEX_LAYOUT, TilePickingProxy, calculate_tile_height};
use crate::sprite_material::{Outline, SpriteMaterial, SpriteMaterials};
use bevy::asset::AssetId;
use bevy::ecs::system::SystemParam;
use bevy::image::TextureAccessError;
use bevy::prelude::*;
use bevy::render::render_resource::{Extent3d, TextureDimension};
use simulation::{Battle, BattleUnitId, GameMap, Hex, Unit, UnitKind};
use std::collections::HashSet;

/// Shows every placed unit of the [Battle] as a billboard sprite standing on its tile.
///
/// Unit entities are spawned, moved and despawned to match the [Battle] whenever it changes.
/// A sprite stands in for its unit's tile when picking, and is outlined while its unit is hovered or selected.
pub(super) struct UnitSpritesPlugin;
impl Plugin for UnitSpritesPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Startup, create_sprite_mesh);
        app.init_resource::<PaddedSpriteImages>();
        app.add_systems(
            Update,
            (
                sync_unit_entities
                    .run_if(resource_exists_and_changed::<Battle>)
                    .in_set(BattleSystems::UnitEntities),
                (fit_sprites_to_images, face_camera)
                    .chain()
                    .after(BattleSystems::UnitEntities),
                update_outlines.after(BattleSystems::Selection),
            )
                .run_if(in_state(AppState::Battle)),
        );
    }
}

/// How many sprite pixels span one meter in the world.
const PIXELS_PER_METER: f32 = 16.0;

/// Transparent texels added around every sprite image, so the outline fits around the sprite.
const SPRITE_MARGIN: u32 = 1;

/// A placed unit of the [Battle], standing on its tile.
#[derive(Component, Debug)]
pub struct UnitEntity {
    pub unit: BattleUnitId,
}

/// The sprite of a [UnitEntity], a child of it. Picking it counts as picking the unit's tile.
#[derive(Component, Debug)]
pub struct UnitSprite;

/// A sprite whose image is not loaded yet, so its size is not known. It stays hidden until then.
#[derive(Component)]
struct PendingSpriteSize(Handle<Image>);

/// The materials a sprite switches between when its outline changes.
#[derive(Component)]
struct OutlineMaterials(SpriteMaterials);

/// A quad of one by one meter, standing upright on the middle of its bottom edge.
#[derive(Resource)]
struct SpriteMesh(Handle<Mesh>);

/// The sprite images that already got their transparent margin.
#[derive(Resource, Default)]
struct PaddedSpriteImages(HashSet<AssetId<Image>>);

fn create_sprite_mesh(mut commands: Commands, mut meshes: ResMut<Assets<Mesh>>) {
    let mesh = Mesh::from(Rectangle::new(1.0, 1.0)).translated_by(Vec3::new(0.0, 0.5, 0.0));
    commands.insert_resource(SpriteMesh(meshes.add(mesh)));
}

fn sync_unit_entities(
    mut commands: Commands,
    battle: Res<Battle>,
    map: Res<GameMap>,
    mut unit_entities: Query<(Entity, &UnitEntity, &mut Transform, &Children)>,
    mut proxies: Query<&mut TilePickingProxy>,
    assets: SpriteAssets,
) {
    let mut shown = HashSet::new();
    for (entity, unit_entity, mut transform, children) in &mut unit_entities {
        match battle.position(unit_entity.unit) {
            Some(hex) => {
                transform.translation = world_position(&map, hex);
                for child in children {
                    if let Ok(mut proxy) = proxies.get_mut(*child) {
                        proxy.hex = hex;
                    }
                }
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
        let Some(visuals) = assets.visuals(&unit.unit) else {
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
                UnitSprite,
                TilePickingProxy { hex },
                PendingSpriteSize(visuals.sprite.clone()),
                Mesh3d(assets.mesh.0.clone()),
                MeshMaterial3d(visuals.materials.get(Outline::None).clone()),
                OutlineMaterials(visuals.materials.clone()),
                Transform::default(),
                Visibility::Hidden,
                Pickable::default(),
            )],
        ));
    }
}

/// What unit sprites are made of.
#[derive(SystemParam)]
struct SpriteAssets<'w> {
    classes: Res<'w, UnitClassManifest>,
    monsters: Res<'w, MonsterManifest>,
    mesh: Res<'w, SpriteMesh>,
}

impl SpriteAssets<'_> {
    /// The visuals of a unit's class, or of its monster.
    fn visuals(&self, unit: &Unit) -> Option<&UnitVisuals> {
        match unit.kind {
            UnitKind::Humanoid { class, .. } => self.classes.visuals.get(&class),
            UnitKind::Monster(monster) => self.monsters.visuals.get(&monster),
        }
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

/// Sprites that are waiting for their image to load.
type PendingSprites<'w, 's> = Query<
    'w,
    's,
    (
        Entity,
        &'static PendingSpriteSize,
        &'static OutlineMaterials,
        &'static mut Transform,
        &'static mut Visibility,
    ),
>;

/// Once a sprite's image is loaded, gives the image its transparent margin, scales the sprite to the
/// image's size and shows it.
///
/// The margin sinks into the tile, so the sprite still stands on it.
fn fit_sprites_to_images(
    mut commands: Commands,
    mut sprites: PendingSprites,
    mut images: ResMut<Assets<Image>>,
    mut materials: ResMut<Assets<SpriteMaterial>>,
    mut padded: ResMut<PaddedSpriteImages>,
) {
    for (entity, pending, outline_materials, mut transform, mut visibility) in &mut sprites {
        let id = pending.0.id();
        if !padded.0.contains(&id) {
            let Some(image) = images.get(id) else {
                continue;
            };
            match with_transparent_margin(image, SPRITE_MARGIN) {
                Ok(with_margin) => {
                    if let Some(mut image) = images.get_mut(id) {
                        *image = with_margin;
                    }
                    // Materials keep using the image they were prepared with until they change themselves.
                    for outline in [Outline::None, Outline::Hovered, Outline::Selected] {
                        materials.get_mut(outline_materials.0.get(outline));
                    }
                }
                Err(error) => error!(
                    "Unable to add a margin to a sprite, its outline may be cut off: {error}"
                ),
            }
            padded.0.insert(id);
        }
        let Some(image) = images.get(id) else {
            continue;
        };

        let size = image.size_f32() / PIXELS_PER_METER;
        transform.scale = Vec3::new(size.x, size.y, 1.0);
        transform.translation.y = -(SPRITE_MARGIN as f32) / PIXELS_PER_METER;
        *visibility = Visibility::Inherited;
        commands.entity(entity).remove::<PendingSpriteSize>();
    }
}

/// A copy of `image` with `margin` transparent texels added on every side.
fn with_transparent_margin(image: &Image, margin: u32) -> Result<Image, TextureAccessError> {
    let size = image.size();
    let transparent = vec![0; image.pixel_bytes(UVec3::ZERO)?.len()];
    let mut padded = Image::new_fill(
        Extent3d {
            width: size.x + 2 * margin,
            height: size.y + 2 * margin,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        &transparent,
        image.texture_descriptor.format,
        image.asset_usage,
    );
    padded.sampler = image.sampler.clone();

    for y in 0..size.y {
        for x in 0..size.x {
            let texel = image.pixel_bytes(UVec3::new(x, y, 0))?;
            padded
                .pixel_bytes_mut(UVec3::new(x + margin, y + margin, 0))?
                .copy_from_slice(texel);
        }
    }
    Ok(padded)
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

/// Unit entities that were just selected or hovered.
type NewlyMarked<'w, 's> = Query<'w, 's, Entity, Or<(Added<Selected>, Added<Hovered>)>>;

/// Whether a unit entity is selected and hovered, and its children to find its sprite.
type OutlineState<'w, 's> =
    Query<'w, 's, (Has<Selected>, Has<Hovered>, &'static Children), With<UnitEntity>>;

/// Switches the outline of the sprites whose units were selected, deselected, hovered or unhovered.
fn update_outlines(
    added: NewlyMarked,
    mut deselected: RemovedComponents<Selected>,
    mut unhovered: RemovedComponents<Hovered>,
    units: OutlineState,
    mut sprites: Query<(&OutlineMaterials, &mut MeshMaterial3d<SpriteMaterial>)>,
) {
    let changed: HashSet<Entity> = added
        .iter()
        .chain(deselected.read())
        .chain(unhovered.read())
        .collect();

    for entity in changed {
        // Despawned units need no outline anymore.
        let Ok((selected, hovered, children)) = units.get(entity) else {
            continue;
        };
        let outline = Outline::of(selected, hovered);

        for child in children {
            if let Ok((materials, mut material)) = sprites.get_mut(*child) {
                material.0 = materials.0.get(outline).clone();
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::with_transparent_margin;
    use bevy::asset::RenderAssetUsages;
    use bevy::prelude::*;
    use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};

    #[test]
    fn margin_surrounds_the_image_with_transparent_texels() {
        let opaque = [255, 0, 0, 255];
        let image = Image::new_fill(
            Extent3d {
                width: 2,
                height: 1,
                depth_or_array_layers: 1,
            },
            TextureDimension::D2,
            &opaque,
            TextureFormat::Rgba8UnormSrgb,
            RenderAssetUsages::default(),
        );

        let padded = with_transparent_margin(&image, 1).unwrap();

        assert_eq!(UVec2::new(4, 3), padded.size());
        for y in 0..3 {
            for x in 0..4 {
                let inside = y == 1 && (x == 1 || x == 2);
                let expected: &[u8] = if inside { &opaque } else { &[0, 0, 0, 0] };
                assert_eq!(
                    expected,
                    padded.pixel_bytes(UVec3::new(x, y, 0)).unwrap(),
                    "texel {x}, {y}"
                );
            }
        }
    }
}
