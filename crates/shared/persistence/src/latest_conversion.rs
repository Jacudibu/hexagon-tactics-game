use crate::data::latest::*;
use hexx::Hex;
use hexx::storage::{HexStore, HexagonalMap};
use types::*;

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

impl Into<GameMap> for GameMapV1 {
    fn into(self) -> GameMap {
        GameMap {
            radius: self.radius,
            tiles: HexagonalMap::new(Hex::ZERO, self.radius as u32, |x| {
                self.tiles.get(x).unwrap().into()
            }),
        }
    }
}

impl Into<TileData> for &TileDataV1 {
    fn into(self) -> TileData {
        TileData {
            height: self.height,
            fluid: self.fluid.clone().map(|x| x.into()),
            surface: self.surface,
        }
    }
}

impl Into<Fluid> for FluidV1 {
    fn into(self) -> Fluid {
        Fluid {
            kind: self.kind,
            height: self.height,
        }
    }
}
