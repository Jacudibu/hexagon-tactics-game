mod map_change_requests;
mod map_change_tiles;
mod map_gizmos;
mod map_highlighting;
mod map_plugin;
mod map_spawning;
mod map_tile_picking;

use bevy::prelude::{States, Vec2};
use hexx::{HexLayout, HexOrientation};
pub use map_plugin::MapPlugin;

pub const METERS_PER_TILE_HEIGHT_UNIT: f32 = 0.5;
pub const MAX_HEIGHT: u8 = 30;
/// Deeper fluids would block movement, so the map editor doesn't allow them for now.
pub const MAX_FLUID_HEIGHT: u8 = simulation::MAX_FLUID_DEPTH;

pub const HEX_LAYOUT: HexLayout = HexLayout {
    scale: Vec2::splat(1.0),
    origin: Vec2::ZERO,
    orientation: HexOrientation::Pointy,
};

#[must_use]
pub fn calculate_tile_height(tile_height: u8) -> f32 {
    tile_height as f32 * METERS_PER_TILE_HEIGHT_UNIT
}

#[must_use]
pub fn calculate_fluid_height(tile_height: u8, fluid_height: u8) -> f32 {
    ((tile_height + fluid_height) as f32 - 0.2) * METERS_PER_TILE_HEIGHT_UNIT
}

/// Height of the fluid column between a tile top and the fluid surface.
#[must_use]
pub fn calculate_fluid_column_height(fluid_height: u8) -> f32 {
    calculate_fluid_height(0, fluid_height)
}

pub use map_change_requests::{TileChangeRequest, TileChangedEvent};
pub use map_highlighting::{
    ActiveUnitHighlights, AttackHighlights, AttackShade, EnemySpawnHighlights, PATH_LINE_COLOR,
    PATH_LINE_OUTLINE_COLOR, PathLine, PlayerSpawnHighlights, RangeHighlights, RangeShade,
};
pub use map_spawning::{LoadMapCommand, UnloadMapCommand};
pub use map_tile_picking::CursorOnTile;
pub use map_tile_picking::{OnTileClicked, TilePickingProxy, TilePickingSystems};

#[derive(Debug, Clone, Copy, Default, Eq, PartialEq, Hash, States)]
pub enum MapState {
    /// No map has been loaded.
    #[default]
    Unloaded,

    /// A map is currently being despawned. Right now, this state resolves within a frame.
    Despawning,

    /// A map is in the process of spawning. Right now, this state resolves within a frame.
    Spawning,

    /// A map has been fully spawned and is ready to be used.
    Ready,
}
