use crate::{FluidData, TileSurfaceData};
use leafwing_manifest::identifier::Id;

pub const SURFACE_GRASS: Id<TileSurfaceData> = Id::from_name("Grass");
pub const FLUID_WATER: Id<FluidData> = Id::from_name("Water");
pub const FLUID_LAVA: Id<FluidData> = Id::from_name("Lava");
