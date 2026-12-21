use crate::load::HighlightMaterials;
use crate::map::map_highlighting::HighlightedTiles;
use bevy::asset::Handle;
use bevy::pbr::StandardMaterial;
use bevy::prelude::{Component, Resource};
use simulation::Hex;

#[derive(Component, Default)]
pub struct AttackHighlightMarker;

/// Tiles an attack can reach, each in a shade telling whether the attack can hit something there, and the
/// tiles the attack would cover if used on the hovered tile.
#[derive(Debug, Resource, PartialEq)]
pub struct AttackHighlights {
    pub tiles: Vec<(Hex, AttackShade)>,
}

/// How strongly a tile of [AttackHighlights] is shown.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AttackShade {
    /// Within the attack's range.
    InRange,
    /// Holds a valid target.
    Target,
    /// Covered by the attack if it is used on the hovered tile. May lie beyond the attack's range.
    Covered,
}

impl AttackShade {
    fn material(self, materials: &HighlightMaterials) -> Handle<StandardMaterial> {
        match self {
            Self::InRange => materials.attack_range.clone(),
            Self::Target => materials.attack.clone(),
            Self::Covered => materials.attack_hovered.clone(),
        }
    }
}

impl HighlightedTiles for AttackHighlights {
    fn tiles(&self) -> impl Iterator<Item = &Hex> {
        self.tiles.iter().map(|(hex, _)| hex)
    }

    fn material(materials: &HighlightMaterials) -> Handle<StandardMaterial> {
        materials.attack.clone()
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
        "Attack"
    }

    fn extra_height() -> f32 {
        0.0075
    }
}
