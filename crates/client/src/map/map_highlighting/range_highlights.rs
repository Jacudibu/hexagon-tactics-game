use crate::load::HighlightMaterials;
use crate::map::map_highlighting::HighlightedTiles;
use bevy::asset::Handle;
use bevy::pbr::StandardMaterial;
use bevy::prelude::{Component, Resource};
use simulation::Hex;

#[derive(Component, Default)]
pub struct RangeHighlightMarker;

/// Tiles within some range, each in a shade, e.g. by what reaching it costs.
#[derive(Debug, Resource, PartialEq)]
pub struct RangeHighlights {
    pub tiles: Vec<(Hex, RangeShade)>,
}

/// How dark a tile of [RangeHighlights] is shown.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RangeShade {
    Light,
    Medium,
    Dark,
}

impl RangeShade {
    fn material(self, materials: &HighlightMaterials) -> Handle<StandardMaterial> {
        match self {
            Self::Light => materials.range.clone(),
            Self::Medium => materials.range_medium.clone(),
            Self::Dark => materials.range_dark.clone(),
        }
    }
}

impl HighlightedTiles for RangeHighlights {
    fn tiles(&self) -> impl Iterator<Item = &Hex> {
        self.tiles.iter().map(|(hex, _)| hex)
    }

    fn material(materials: &HighlightMaterials) -> Handle<StandardMaterial> {
        materials.range.clone()
    }

    fn tile_materials(
        &self,
        materials: &HighlightMaterials,
    ) -> impl Iterator<Item = (Hex, Handle<StandardMaterial>)> {
        self.tiles
            .iter()
            .map(|(hex, shade)| (*hex, shade.material(materials)))
    }

    fn name<'a>() -> &'a str {
        "Range"
    }
}
