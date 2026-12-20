//! The material of tile and fluid meshes: a [StandardMaterial] with the tile outline drawn on top.
//!
//! The outline is drawn along the six edges of a top face and along the vertical edges of a column.
//! See `assets/shaders/tile_outline.wesl` for how it is drawn.

use crate::map::HEX_LAYOUT;
use bevy::pbr::{ExtendedMaterial, MaterialExtension};
use bevy::prelude::*;
use bevy::render::render_resource::{AsBindGroup, ShaderType};
use bevy::shader::ShaderRef;

/// Material of all tile and fluid meshes.
pub type TileMaterial = ExtendedMaterial<StandardMaterial, TileOutline>;

const SHADER_PATH: &str = "shaders/tile_outline.wesl";

/// Color of the outline. Black, with the alpha setting how strongly it covers the surface.
pub const OUTLINE_COLOR: Srgba = Srgba::new(0.0, 0.0, 0.0, 0.4);

/// Width of the outline on each face, in meters.
pub const OUTLINE_WIDTH: f32 = 0.03;

pub struct TileMaterialPlugin;
impl Plugin for TileMaterialPlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins(MaterialPlugin::<TileMaterial>::default());
    }
}

/// The outline part of a [TileMaterial].
#[derive(Asset, AsBindGroup, Reflect, Debug, Clone, PartialEq)]
pub struct TileOutline {
    // Bindings 0-99 belong to the StandardMaterial.
    #[uniform(100)]
    pub settings: TileOutlineSettings,
}

#[derive(ShaderType, Reflect, Debug, Clone, Copy, PartialEq)]
pub struct TileOutlineSettings {
    /// Linear RGBA.
    pub color: Vec4,
    /// Width of the outline on each face, in meters. Zero or less draws no outline.
    pub width: f32,
    /// Distance from the center of a hexagon to its corners, in meters.
    pub hex_size: f32,
}

impl TileOutline {
    /// The regular tile outline.
    #[must_use]
    pub fn visible() -> Self {
        Self {
            settings: TileOutlineSettings {
                color: LinearRgba::from(OUTLINE_COLOR).to_vec4(),
                width: OUTLINE_WIDTH,
                hex_size: HEX_LAYOUT.scale.x,
            },
        }
    }

    /// No outline at all, e.g. for tile tops underneath a fluid, where the fluid surface gets the outline instead.
    #[must_use]
    pub fn hidden() -> Self {
        let mut outline = Self::visible();
        outline.settings.width = 0.0;
        outline
    }
}

impl MaterialExtension for TileOutline {
    fn fragment_shader() -> ShaderRef {
        SHADER_PATH.into()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn visible_outline_is_semi_transparent_black() {
        let settings = TileOutline::visible().settings;

        assert_eq!(Vec4::new(0.0, 0.0, 0.0, 0.4), settings.color);
        assert!(settings.width > 0.0);
        assert_eq!(1.0, settings.hex_size);
    }

    #[test]
    fn hidden_outline_has_no_width() {
        assert_eq!(0.0, TileOutline::hidden().settings.width);
    }

    #[test]
    fn shader_file_exists() {
        let path = format!("{}/../../assets/{SHADER_PATH}", env!("CARGO_MANIFEST_DIR"));
        assert!(std::path::Path::new(&path).exists(), "{path}");
    }
}
