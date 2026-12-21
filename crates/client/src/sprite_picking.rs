//! A picking backend for meshes showing a [SpriteMaterial], which ignores the transparent parts of the
//! sprite. The mesh picking backend only tests the triangles, so the transparent texels around a sprite
//! would block the tiles behind it.

use crate::sprite_material::SpriteMaterial;
use bevy::picking::PickingSystems;
use bevy::picking::backend::ray::RayMap;
use bevy::picking::backend::{HitData, PointerHits};
use bevy::picking::mesh_picking::ray_cast::MeshRayCastSettings;
use bevy::prelude::*;

/// Adds the picking backend for [SpritePickable] meshes.
pub struct SpriteAlphaPickingPlugin;
impl Plugin for SpriteAlphaPickingPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(PreUpdate, update_hits.in_set(PickingSystems::Backend));
        #[cfg(debug_assertions)]
        add_pickable_conflict_checks(app);
    }
}

/// Panics when an entity gets both [SpritePickable] and [Pickable], whichever comes first.
/// Only in debug builds.
#[cfg(debug_assertions)]
fn add_pickable_conflict_checks(app: &mut App) {
    // Runs when either of them is added.
    app.add_observer(
        |add: On<Add<(SpritePickable, Pickable)>>,
         both: Query<(), (With<SpritePickable>, With<Pickable>)>| {
            assert!(
                !both.contains(add.entity),
                "an entity has both SpritePickable and Pickable, so the mesh picking backend picks \
                 its whole mesh, including the transparent parts of its sprite"
            );
        },
    );
}

/// Makes a mesh with a [SpriteMaterial] pickable only where its sprite is drawn, which is where the
/// texture's alpha passes the material's [AlphaMode::Mask] cutoff, or is above zero for other alpha modes.
///
/// Don't also add [Pickable], or the mesh picking backend picks the whole mesh too. Debug builds panic
/// when an entity has both.
#[derive(Component, Debug, Default)]
pub struct SpritePickable;

/// Casts the pointer rays against [SpritePickable] meshes, and reports the hits on drawn texels.
///
/// Follows the [MeshPickingSettings] in which cameras pick and whether hidden meshes are hit.
#[expect(clippy::too_many_arguments, reason = "a Bevy system")]
fn update_hits(
    settings: Res<MeshPickingSettings>,
    ray_map: Res<RayMap>,
    cameras: Query<(&Camera, Has<MeshPickingCamera>)>,
    sprites: Query<&MeshMaterial3d<SpriteMaterial>, With<SpritePickable>>,
    materials: Res<Assets<SpriteMaterial>>,
    images: Res<Assets<Image>>,
    mut ray_cast: MeshRayCast,
    mut hits_writer: MessageWriter<PointerHits>,
) {
    for (&ray_id, &ray) in ray_map.iter() {
        let Ok((camera, is_picking_camera)) = cameras.get(ray_id.camera) else {
            continue;
        };
        if settings.require_markers && !is_picking_camera {
            continue;
        }

        let cast_settings = MeshRayCastSettings {
            visibility: settings.ray_cast_visibility,
            filter: &|entity| sprites.contains(entity),
            // A transparent texel in front must not hide a sprite behind it.
            early_exit_test: &|_| false,
        };
        let picks: Vec<_> = ray_cast
            .cast_ray(ray, &cast_settings)
            .iter()
            .filter(|(entity, hit)| {
                let Some(uv) = hit.uv else {
                    return false;
                };
                sprites
                    .get(*entity)
                    .ok()
                    .and_then(|material| materials.get(&material.0))
                    .is_some_and(|material| is_drawn_at(&material.base, &images, uv))
            })
            .map(|(entity, hit)| {
                let hit_data = HitData::new(
                    ray_id.camera,
                    hit.distance,
                    Some(hit.point),
                    Some(hit.normal),
                );
                (*entity, hit_data)
            })
            .collect();

        if !picks.is_empty() {
            hits_writer.write(PointerHits::new(ray_id.pointer, picks, camera.order as f32));
        }
    }
}

/// Whether `material` draws its texture at `uv`. False while the texture is not loaded.
fn is_drawn_at(material: &StandardMaterial, images: &Assets<Image>, uv: Vec2) -> bool {
    let Some(image) = material
        .base_color_texture
        .as_ref()
        .and_then(|texture| images.get(texture))
    else {
        return false;
    };
    let Some(alpha) = alpha_at(image, uv) else {
        return false;
    };
    match material.alpha_mode {
        AlphaMode::Mask(cutoff) => alpha >= cutoff,
        _ => alpha > 0.0,
    }
}

/// The alpha of the texel of `image` at `uv`, sampled without filtering like the sprites are.
/// None if the image's data can't be read.
fn alpha_at(image: &Image, uv: Vec2) -> Option<f32> {
    let size = image.size();
    if size.x == 0 || size.y == 0 {
        return None;
    }
    let texel = (uv.clamp(Vec2::ZERO, Vec2::ONE) * size.as_vec2())
        .as_uvec2()
        .min(size - UVec2::ONE);
    match image.get_color_at(texel.x, texel.y) {
        Ok(color) => Some(color.alpha()),
        Err(error) => {
            warn_once!("Unable to read a sprite's alpha for picking: {error}");
            None
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::asset::RenderAssetUsages;
    use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};

    /// A 2x2 image whose left column is opaque and whose right column is transparent.
    fn half_transparent_image() -> Image {
        let opaque = [255, 255, 255, 255];
        let transparent = [0, 0, 0, 0];
        let data = [opaque, transparent, opaque, transparent].concat();
        Image::new(
            Extent3d {
                width: 2,
                height: 2,
                depth_or_array_layers: 1,
            },
            TextureDimension::D2,
            data,
            TextureFormat::Rgba8UnormSrgb,
            RenderAssetUsages::default(),
        )
    }

    fn material_with(images: &mut Assets<Image>, alpha_mode: AlphaMode) -> StandardMaterial {
        StandardMaterial {
            base_color_texture: Some(images.add(half_transparent_image())),
            alpha_mode,
            ..default()
        }
    }

    #[test]
    fn a_sprite_is_drawn_only_where_its_texture_is_opaque() {
        let mut images = Assets::<Image>::default();
        let material = material_with(&mut images, AlphaMode::Mask(0.5));

        assert!(is_drawn_at(&material, &images, Vec2::new(0.25, 0.25)));
        assert!(is_drawn_at(&material, &images, Vec2::new(0.25, 0.75)));
        assert!(!is_drawn_at(&material, &images, Vec2::new(0.75, 0.25)));
        assert!(!is_drawn_at(&material, &images, Vec2::new(0.75, 0.75)));
    }

    #[test]
    fn the_edges_of_the_texture_are_sampled_from_the_outermost_texels() {
        let mut images = Assets::<Image>::default();
        let material = material_with(&mut images, AlphaMode::Mask(0.5));

        assert!(is_drawn_at(&material, &images, Vec2::ZERO));
        assert!(!is_drawn_at(&material, &images, Vec2::ONE));
    }

    #[test]
    fn a_sprite_without_a_loaded_texture_is_not_drawn() {
        let images = Assets::<Image>::default();
        let material = StandardMaterial {
            base_color_texture: Some(Handle::default()),
            ..default()
        };

        assert!(!is_drawn_at(&material, &images, Vec2::splat(0.25)));
    }

    #[cfg(debug_assertions)]
    fn app_with_conflict_checks() -> App {
        let mut app = App::new();
        add_pickable_conflict_checks(&mut app);
        app
    }

    #[test]
    #[cfg(debug_assertions)]
    #[should_panic(expected = "both SpritePickable and Pickable")]
    fn adding_pickable_to_a_sprite_pickable_entity_panics_in_debug_builds() {
        let mut app = app_with_conflict_checks();
        let entity = app.world_mut().spawn(SpritePickable).id();
        app.world_mut()
            .entity_mut(entity)
            .insert(Pickable::default());
    }

    #[test]
    #[cfg(debug_assertions)]
    #[should_panic(expected = "both SpritePickable and Pickable")]
    fn adding_sprite_pickable_to_a_pickable_entity_panics_in_debug_builds() {
        let mut app = app_with_conflict_checks();
        let entity = app.world_mut().spawn(Pickable::default()).id();
        app.world_mut().entity_mut(entity).insert(SpritePickable);
    }

    #[test]
    #[cfg(debug_assertions)]
    #[should_panic(expected = "both SpritePickable and Pickable")]
    fn spawning_both_at_once_panics_in_debug_builds() {
        let mut app = app_with_conflict_checks();
        app.world_mut().spawn((SpritePickable, Pickable::default()));
    }
}
