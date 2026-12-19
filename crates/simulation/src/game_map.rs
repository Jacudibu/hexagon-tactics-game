use crate::{FluidData, Id, SpawnTiles, TileSurfaceData};
use hexx::Hex;
use hexx::storage::{HexStore, HexagonalMap};

/// An individual map on which a combat encounter may occur.
#[cfg_attr(feature = "bevy", derive(bevy_ecs::resource::Resource))]
pub struct GameMap {
    pub radius: u8,
    pub tiles: HexagonalMap<TileData>,
    /// Sets of tiles where units are placed before a battle. A battle uses one of them.
    pub spawn_positions: Vec<SpawnTiles>,
}

impl GameMap {
    pub fn get_tile(&self, coordinate: Hex) -> Option<&TileData> {
        self.tiles.get(coordinate)
    }

    pub fn get_tile_unchecked(&self, coordinate: Hex) -> &TileData {
        self.get_tile(coordinate).unwrap()
    }

    pub fn get_tile_mut(&mut self, coordinate: Hex) -> Option<&mut TileData> {
        self.tiles.get_mut(coordinate)
    }

    pub fn get_tile_mut_unchecked(&mut self, coordinate: Hex) -> &mut TileData {
        self.get_tile_mut(coordinate).unwrap()
    }
}

#[derive(Clone)]
pub struct TileData {
    pub height: u8,
    pub surface: Id<TileSurfaceData>,
    pub fluid: Option<Fluid>,
}

#[derive(Clone)]
pub struct Fluid {
    pub height: u8,
    pub kind: Id<FluidData>,
}
