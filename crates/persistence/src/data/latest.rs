use hexx::storage::HexagonalMap;
use serde::{Deserialize, Serialize};
use simulation::{FluidData, Id, TileSurfaceData};

#[derive(Serialize, Deserialize)]
pub struct GameMapV1 {
    pub radius: u8,
    pub tiles: HexagonalMap<TileDataV1>,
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
