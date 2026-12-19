//! Game rules and the plain data they work on.
//!
//! This crate does not depend on Bevy. The optional `bevy` feature only adds derives,
//! so types can be used as resources or components without wrappers.

mod base_stats;
mod definitions;
mod game_map;
mod id;
mod pathfinding;
pub mod required_constants;
mod unit;
mod unit_stats;

pub use base_stats::BaseStats;
pub use definitions::{Definitions, FluidData, TileSurfaceData, UnitRace};
pub use game_map::{Fluid, GameMap, TileData};
pub use hexx::Hex;
pub use hexx::storage::HexagonalMap;
pub use id::Id;
pub use unit::{Unit, UnitClass};
pub use unit_stats::UnitStats;
