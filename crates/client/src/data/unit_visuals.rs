use crate::sprite_material::{SpriteMaterial, SpriteMaterials};
use bevy::asset::{AssetServer, Assets, Handle};
use bevy::image::{Image, ImageLoaderSettings, ImageSampler};
use bevy::pbr::StandardMaterial;
use bevy::prelude::{AlphaMode, World};
use std::path::PathBuf;

/// The visuals of a unit class or a monster: the sprites its units are shown with, alive and dead.
#[derive(Debug)]
pub struct UnitVisuals {
    pub alive: SpriteVisuals,
    /// Shown for corpses.
    pub dead: SpriteVisuals,
}

impl UnitVisuals {
    /// Loads the sprites at `alive` and `dead`, relative to the assets folder.
    pub(super) fn load(alive: PathBuf, dead: PathBuf, world: &mut World) -> Self {
        Self {
            alive: SpriteVisuals::load(alive, world),
            dead: SpriteVisuals::load(dead, world),
        }
    }

    /// The sprite of a unit that is `alive` or dead.
    #[must_use]
    pub fn sprite(&self, alive: bool) -> &SpriteVisuals {
        if alive { &self.alive } else { &self.dead }
    }
}

/// One sprite of a unit, with its materials.
#[derive(Debug)]
pub struct SpriteVisuals {
    /// The sprite's image, whose size decides the size of the sprite in the world.
    pub sprite: Handle<Image>,
    /// Materials showing the sprite with each outline, shared by all units with these visuals.
    pub materials: SpriteMaterials,
}

impl SpriteVisuals {
    /// Loads the sprite at `path`, relative to the assets folder, without texture filtering.
    fn load(path: PathBuf, world: &mut World) -> Self {
        let sprite: Handle<Image> = world
            .resource::<AssetServer>()
            .load_builder()
            .with_settings(|settings: &mut ImageLoaderSettings| {
                settings.sampler = ImageSampler::nearest();
            })
            .load(path);

        let base = StandardMaterial {
            base_color_texture: Some(sprite.clone()),
            alpha_mode: AlphaMode::Mask(0.5),
            perceptual_roughness: 1.0,
            reflectance: 0.0,
            ..Default::default()
        };
        let materials =
            SpriteMaterials::new(base, &mut world.resource_mut::<Assets<SpriteMaterial>>());

        Self { sprite, materials }
    }
}
