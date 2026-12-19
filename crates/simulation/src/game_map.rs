use crate::{FluidData, Id, TileSurfaceData, required_constants};
use hexx::Hex;
use hexx::storage::{HexStore, HexagonalMap};

/// An individual map on which a combat encounter may occur.
#[cfg_attr(feature = "bevy", derive(bevy_ecs::resource::Resource))]
pub struct GameMap {
    pub radius: u8,
    pub tiles: HexagonalMap<TileData>,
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

impl Default for TileData {
    fn default() -> Self {
        Self {
            height: 0,
            surface: required_constants::SURFACE_GRASS,
            fluid: None,
        }
    }
}

#[derive(Clone)]
pub struct Fluid {
    pub height: u8,
    pub kind: Id<FluidData>,
}
