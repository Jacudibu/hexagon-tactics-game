use crate::data::latest::*;
use hexx::Hex;
use hexx::storage::{HexStore, HexagonalMap};
use simulation::{Fluid, GameMap, TileData};

impl From<&GameMap> for GameMapV1 {
    fn from(value: &GameMap) -> Self {
        let map = HexagonalMap::new(Hex::ZERO, value.radius as u32, |hex| {
            value.tiles.get(hex).unwrap().into()
        });

        Self {
            radius: value.radius,
            tiles: map,
        }
    }
}

impl From<&TileData> for TileDataV1 {
    fn from(value: &TileData) -> Self {
        Self {
            height: value.height,
            fluid: value.fluid.as_ref().map(|x| x.into()),
            surface: value.surface,
        }
    }
}

impl From<&Fluid> for FluidV1 {
    fn from(value: &Fluid) -> Self {
        Self {
            height: value.height,
            kind: value.kind,
        }
    }
}

impl From<GameMapV1> for GameMap {
    fn from(value: GameMapV1) -> Self {
        GameMap {
            radius: value.radius,
            tiles: HexagonalMap::new(Hex::ZERO, value.radius as u32, |x| {
                value.tiles.get(x).unwrap().into()
            }),
        }
    }
}

impl From<&TileDataV1> for TileData {
    fn from(value: &TileDataV1) -> Self {
        TileData {
            height: value.height,
            fluid: value.fluid.clone().map(|x| x.into()),
            surface: value.surface,
        }
    }
}

impl From<FluidV1> for Fluid {
    fn from(value: FluidV1) -> Self {
        Fluid {
            kind: value.kind,
            height: value.height,
        }
    }
}
