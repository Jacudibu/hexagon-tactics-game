use hexx::Hex;
use hexx::storage::HexagonalMap;
use serde::{Deserialize, Serialize};
use simulation::{FluidData, Id, TileSurfaceData};

/// The format version written into every map file.
pub const MAP_FORMAT_VERSION: u32 = 1;

#[derive(Serialize, Deserialize)]
pub struct GameMapV1 {
    /// Always [`MAP_FORMAT_VERSION`]. Checked before the rest of the file is read.
    pub version: u32,
    pub radius: u8,
    pub tiles: HexagonalMap<TileDataV1>,
    pub spawn_positions: Vec<SpawnTilesV1>,
}

#[derive(Serialize, Deserialize)]
pub struct TileDataV1 {
    pub height: u8,
    pub surface: Id<TileSurfaceData>,
    pub fluid: Option<FluidV1>,
}

#[derive(Serialize, Deserialize, Clone)]
pub struct FluidV1 {
    pub height: u8,
    pub kind: Id<FluidData>,
}

#[derive(Serialize, Deserialize)]
pub struct SpawnTilesV1 {
    pub player: Vec<Hex>,
    pub enemy: Vec<Hex>,
}
