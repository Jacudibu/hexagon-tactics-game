mod active_unit_highlights;
mod attack_highlights;
mod cursor_highlights;
mod map_highlight_plugin;
mod path_highlights;
mod range_highlights;
mod spawn_highlights;

use crate::load::HighlightMaterials;
use bevy::asset::Handle;
use bevy::pbr::StandardMaterial;
use hexx::Hex;

trait HighlightedTiles {
    fn tiles(&self) -> impl Iterator<Item = &Hex>;

    fn material(materials: &HighlightMaterials) -> Handle<StandardMaterial>;

    fn name<'a>() -> &'a str;

    /// Vertical to the Hexagon Mesh.
    /// Used for layering highlights which aren't mutually exclusive to avoid z-fighting.
    fn extra_height() -> f32 {
        0.005
    }
}

pub use active_unit_highlights::ActiveUnitHighlights;
pub use map_highlight_plugin::MapHighlightPlugin;
pub use spawn_highlights::{EnemySpawnHighlights, PlayerSpawnHighlights};
