use crate::TileSurfaceDataManifest;
use crate::manifests::fluid::FluidDataManifest;
use bevy::asset::{AssetServer, Assets, Handle};
use bevy::color::{Color, LinearRgba, Srgba};
use bevy::ecs::system::{SystemParam, SystemState};
use bevy::image::{ImageAddressMode, ImageLoaderSettings, ImageSampler, ImageSamplerDescriptor};
use bevy::pbr::StandardMaterial;
use bevy::prelude::{AlphaMode, Res, ResMut, World};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

pub mod fluid;
pub mod tile_surface;

#[derive(SystemParam)]
pub struct AllDataManifests<'w> {
    pub fluids: Res<'w, FluidDataManifest>,
    pub tiles: Res<'w, TileSurfaceDataManifest>,
}

#[derive(Debug, Serialize, Deserialize, PartialEq)]
pub struct RawMaterial {
    pub base_color: Option<RawColor>,
    pub base_color_texture: Option<PathBuf>,
    pub alpha_mode: Option<RawAlphaMode>,
    pub reflectance: Option<f32>,
    pub perceptual_roughness: Option<f32>,
    pub emissive: Option<RawColor>,
}

#[derive(Debug, Serialize, Deserialize, PartialEq, Default)]
pub enum RawAlphaMode {
    #[default]
    Opaque,
    Mask(f32),
    Blend,
    Premultiplied,
    AlphaToCoverage,
    Add,
    Multiply,
}

impl From<RawAlphaMode> for AlphaMode {
    fn from(value: RawAlphaMode) -> Self {
        match value {
            RawAlphaMode::Opaque => AlphaMode::Opaque,
            RawAlphaMode::Blend => AlphaMode::Blend,
            RawAlphaMode::Mask(value) => AlphaMode::Mask(value),
            RawAlphaMode::Premultiplied => AlphaMode::Premultiplied,
            RawAlphaMode::AlphaToCoverage => AlphaMode::AlphaToCoverage,
            RawAlphaMode::Add => AlphaMode::Add,
            RawAlphaMode::Multiply => AlphaMode::Multiply,
        }
    }
}

#[derive(Debug, Serialize, Deserialize, PartialEq)]
pub enum RawColor {
    Rgb(f32, f32, f32),
    Rgba(f32, f32, f32, f32),
}

impl From<RawColor> for Color {
    fn from(val: RawColor) -> Color {
        match val {
            RawColor::Rgb(r, g, b) => Color::Srgba(Srgba::new(r, g, b, 1.0)),
            RawColor::Rgba(r, g, b, a) => Color::Srgba(Srgba::new(r, g, b, a)),
        }
    }
}

impl From<RawColor> for LinearRgba {
    fn from(val: RawColor) -> LinearRgba {
        match val {
            RawColor::Rgb(r, g, b) => LinearRgba::new(r, g, b, 1.0),
            RawColor::Rgba(r, g, b, a) => LinearRgba::new(r, g, b, a),
        }
    }
}

type MaterialState<'w, 's> =
    SystemState<(Res<'w, AssetServer>, ResMut<'w, Assets<StandardMaterial>>)>;

pub fn parse_raw_material(raw: RawMaterial, world: &mut World) -> Handle<StandardMaterial> {
    let mut state = MaterialState::new(world);
    let (asset_server, mut materials) = state.get_mut(world).unwrap();

    let material = StandardMaterial {
        base_color: raw
            .base_color
            .unwrap_or(RawColor::Rgb(1.0, 1.0, 1.0))
            .into(),
        base_color_texture: raw.base_color_texture.clone().map(|path| {
            asset_server
                .load_builder()
                .with_settings(load_image_with_repeated_address_mode)
                .load(path)
        }),
        alpha_mode: raw.alpha_mode.unwrap_or_default().into(),
        reflectance: raw.reflectance.unwrap_or(0.5),
        perceptual_roughness: raw.perceptual_roughness.unwrap_or(0.5),
        emissive: raw.emissive.unwrap_or(RawColor::Rgb(0.0, 0.0, 0.0)).into(),
        ..Default::default()
    };

    let handle = materials.add(material);
    state.apply(world);

    handle
}

fn load_image_with_repeated_address_mode(settings: &mut ImageLoaderSettings) {
    let sampler = ImageSamplerDescriptor {
        address_mode_u: ImageAddressMode::Repeat,
        address_mode_v: ImageAddressMode::Repeat,
        ..Default::default()
    };

    settings.sampler = ImageSampler::Descriptor(sampler);
}
