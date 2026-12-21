use bevy::asset::{AssetServer, Assets, Handle};
use bevy::image::{Image, ImageLoaderSettings, ImageSampler};
use bevy::pbr::StandardMaterial;
use bevy::prelude::{AlphaMode, World};
use std::path::PathBuf;

/// The visuals of a unit class or a monster: the sprite its units are shown with.
#[derive(Debug)]
pub struct UnitVisuals {
    /// The sprite's image, whose size decides the size of the sprite in the world.
    pub sprite: Handle<Image>,
    /// A material showing the sprite, shared by all units with these visuals.
    pub material: Handle<StandardMaterial>,
}

impl UnitVisuals {
    /// Loads the sprite at `path`, relative to the assets folder, without texture filtering.
    pub(super) fn load(path: PathBuf, world: &mut World) -> Self {
        let sprite: Handle<Image> = world
            .resource::<AssetServer>()
            .load_builder()
            .with_settings(|settings: &mut ImageLoaderSettings| {
                settings.sampler = ImageSampler::nearest();
            })
            .load(path);

        let material = world
            .resource_mut::<Assets<StandardMaterial>>()
            .add(StandardMaterial {
                base_color_texture: Some(sprite.clone()),
                alpha_mode: AlphaMode::Mask(0.5),
                perceptual_roughness: 1.0,
                reflectance: 0.0,
                ..Default::default()
            });

        Self { sprite, material }
    }
}
