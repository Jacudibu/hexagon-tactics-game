mod base_stats;
mod game_map;
mod unit_stats;

use data::{FluidData, required_constants};
pub use hexx::Hex;
pub use hexx::storage::HexagonalMap;
use leafwing_manifest::identifier::Id;

pub use base_stats::BaseStats;
pub use game_map::GameMap;
pub use unit_stats::UnitStats;

#[derive(Clone)]
pub struct TileData {
    pub height: u8,
    pub surface: Id<data::TileSurfaceData>,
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

#[derive(Clone, Copy, Hash, Eq, PartialEq, Debug, Default)]
pub enum TileSurface {
    #[default]
    Grass,
    Stone,
    Sand,
    Earth,
}

#[derive(Clone)]
pub struct Fluid {
    pub height: u8,
    pub kind: Id<FluidData>,
}

pub struct Unit {
    pub name: String,
    pub class: UnitClass,
    pub race: UnitRace,
    pub level: u8,
    pub experience: u8,
    pub current_health: u8,
    pub stats: UnitStats,
}

pub enum UnitRace {
    Hooman,
}

pub enum UnitClass {
    Normie,
    Monster,
}
