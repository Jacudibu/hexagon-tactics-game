//! The material of unit sprites: a [StandardMaterial] with an optional outline around the sprite.
//!
//! The outline is one texel thick and drawn on the transparent texels next to the sprite,
//! so sprite images need a transparent margin for it to fit. See `assets/shaders/sprite_outline.wesl`.

use bevy::color::palettes::tailwind;
use bevy::pbr::{ExtendedMaterial, MaterialExtension};
use bevy::prelude::*;
use bevy::render::render_resource::AsBindGroup;
use bevy::shader::ShaderRef;

/// Material of all unit sprites.
pub type SpriteMaterial = ExtendedMaterial<StandardMaterial, SpriteOutline>;

const SHADER_PATH: &str = "shaders/sprite_outline.wesl";

/// Outline color of a selected unit.
pub const SELECTED_OUTLINE_COLOR: Srgba = tailwind::ORANGE_500;

/// Outline color of a hovered unit, a paler orange than [SELECTED_OUTLINE_COLOR].
pub const HOVERED_OUTLINE_COLOR: Srgba = tailwind::ORANGE_300;

/// Outline color of a unit the hovered attack would hit.
pub const TARGETED_OUTLINE_COLOR: Srgba = tailwind::RED_600;

pub struct SpriteMaterialPlugin;
impl Plugin for SpriteMaterialPlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins(MaterialPlugin::<SpriteMaterial>::default());
    }
}

/// Which outline a sprite is drawn with.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Outline {
    None,
    Hovered,
    Selected,
    /// The unit would be hit by the hovered attack.
    Targeted,
}

impl Outline {
    pub const ALL: [Self; 4] = [Self::None, Self::Hovered, Self::Selected, Self::Targeted];

    /// The outline of a unit that is `selected`, `hovered` and/or `targeted` by the hovered attack. Being
    /// targeted shows over being selected, which shows over being hovered.
    #[must_use]
    pub fn of(selected: bool, hovered: bool, targeted: bool) -> Self {
        if targeted {
            Self::Targeted
        } else if selected {
            Self::Selected
        } else if hovered {
            Self::Hovered
        } else {
            Self::None
        }
    }
}

/// The outline part of a [SpriteMaterial].
#[derive(Asset, AsBindGroup, Reflect, Debug, Clone, PartialEq)]
pub struct SpriteOutline {
    // Bindings 0-99 belong to the StandardMaterial.
    /// Linear RGBA. Zero alpha draws no outline.
    #[uniform(100)]
    pub color: LinearRgba,
}

impl SpriteOutline {
    #[must_use]
    pub fn new(outline: Outline) -> Self {
        let color = match outline {
            Outline::None => LinearRgba::NONE,
            Outline::Hovered => HOVERED_OUTLINE_COLOR.into(),
            Outline::Selected => SELECTED_OUTLINE_COLOR.into(),
            Outline::Targeted => TARGETED_OUTLINE_COLOR.into(),
        };
        Self { color }
    }
}

impl MaterialExtension for SpriteOutline {
    fn fragment_shader() -> ShaderRef {
        SHADER_PATH.into()
    }
}

/// The materials of one sprite image, one for each [Outline], so switching outlines only swaps a handle.
#[derive(Debug, Clone)]
pub struct SpriteMaterials {
    pub none: Handle<SpriteMaterial>,
    pub hovered: Handle<SpriteMaterial>,
    pub selected: Handle<SpriteMaterial>,
    pub targeted: Handle<SpriteMaterial>,
}

impl SpriteMaterials {
    /// Creates the materials showing `base` with each [Outline].
    pub fn new(base: StandardMaterial, materials: &mut Assets<SpriteMaterial>) -> Self {
        let mut add = |outline| {
            materials.add(ExtendedMaterial {
                base: base.clone(),
                extension: SpriteOutline::new(outline),
            })
        };

        Self {
            none: add(Outline::None),
            hovered: add(Outline::Hovered),
            selected: add(Outline::Selected),
            targeted: add(Outline::Targeted),
        }
    }

    #[must_use]
    pub fn get(&self, outline: Outline) -> &Handle<SpriteMaterial> {
        match outline {
            Outline::None => &self.none,
            Outline::Hovered => &self.hovered,
            Outline::Selected => &self.selected,
            Outline::Targeted => &self.targeted,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn selected_outline_shows_over_hovered_outline() {
        assert_eq!(Outline::Selected, Outline::of(true, true, false));
        assert_eq!(Outline::Selected, Outline::of(true, false, false));
        assert_eq!(Outline::Hovered, Outline::of(false, true, false));
        assert_eq!(Outline::None, Outline::of(false, false, false));
    }

    #[test]
    fn targeted_outline_shows_over_selected_and_hovered_outlines() {
        for (selected, hovered) in [(false, false), (true, false), (false, true), (true, true)] {
            assert_eq!(Outline::Targeted, Outline::of(selected, hovered, true));
        }
    }

    #[test]
    fn targeted_outline_is_red() {
        let targeted = SpriteOutline::new(Outline::Targeted).color;

        assert_eq!(1.0, targeted.alpha);
        assert!(targeted.red > targeted.green && targeted.red > targeted.blue);
    }

    #[test]
    fn no_outline_is_transparent() {
        assert_eq!(0.0, SpriteOutline::new(Outline::None).color.alpha);
    }

    #[test]
    fn hovered_outline_is_paler_than_selected_outline() {
        let hovered = SpriteOutline::new(Outline::Hovered).color;
        let selected = SpriteOutline::new(Outline::Selected).color;

        assert_eq!(1.0, hovered.alpha);
        assert_eq!(1.0, selected.alpha);
        // Paler: closer to white, so green and blue are brighter.
        assert!(hovered.green > selected.green);
        assert!(hovered.blue > selected.blue);
    }

    #[test]
    fn shader_file_exists() {
        let path = format!("{}/../../assets/{SHADER_PATH}", env!("CARGO_MANIFEST_DIR"));
        assert!(std::path::Path::new(&path).exists(), "{path}");
    }
}
