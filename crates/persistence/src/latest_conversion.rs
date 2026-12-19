use crate::data::latest::*;
use hexx::Hex;
use hexx::storage::{HexStore, HexagonalMap};
use simulation::{Fluid, GameMap, SpawnTiles, TileData, TileOnBothSides};

impl From<&GameMap> for GameMapV1 {
    fn from(value: &GameMap) -> Self {
        let map = HexagonalMap::new(Hex::ZERO, value.radius as u32, |hex| {
            value.tiles.get(hex).unwrap().into()
        });

        Self {
            version: MAP_FORMAT_VERSION,
            radius: value.radius,
            tiles: map,
            spawn_positions: value.spawn_positions.iter().map(|x| x.into()).collect(),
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

impl From<&SpawnTiles> for SpawnTilesV1 {
    fn from(value: &SpawnTiles) -> Self {
        Self {
            player: value.player().to_vec(),
            enemy: value.enemy().to_vec(),
        }
    }
}

impl TryFrom<GameMapV1> for GameMap {
    type Error = TileOnBothSides;

    fn try_from(value: GameMapV1) -> Result<Self, Self::Error> {
        let spawn_positions = value
            .spawn_positions
            .into_iter()
            .map(|x| SpawnTiles::new(x.player, x.enemy))
            .collect::<Result<Vec<_>, _>>()?;

        Ok(GameMap {
            radius: value.radius,
            tiles: HexagonalMap::new(Hex::ZERO, value.radius as u32, |x| {
                value.tiles.get(x).unwrap().into()
            }),
            spawn_positions,
        })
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
