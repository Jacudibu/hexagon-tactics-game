#![allow(dead_code)]

use crate::{Definitions, FluidData, GameMap, Hex, TileData};

pub struct FindPathParams {
    pub max_distance: u8,
    pub max_jump: u8,
    pub max_fluid_height: u8,
}

pub struct PathData {
    path: Vec<Hex>,
}

#[must_use]
pub fn find_path(
    map: &GameMap,
    fluids: &Definitions<FluidData>,
    from: Hex,
    to: Hex,
    params: FindPathParams,
) -> Option<PathData> {
    if (params.max_distance as u32) < from.unsigned_distance_to(to) {
        return None;
    }

    let result =
        hexx::algorithms::a_star(from, to, |from, to| cost(from, to, map, fluids, &params))?;

    PathData { path: result }.into()
}

#[must_use]
fn cost(
    from: Hex,
    to: Hex,
    map: &GameMap,
    fluids: &Definitions<FluidData>,
    params: &FindPathParams,
) -> Option<u32> {
    cost_inner(
        map.get_tile_unchecked(from),
        map.get_tile_unchecked(to),
        fluids,
        params,
    )
}

#[must_use]
fn cost_inner(
    from: &TileData,
    to: &TileData,
    fluids: &Definitions<FluidData>,
    params: &FindPathParams,
) -> Option<u32> {
    if to.height == 0 {
        return None;
    }

    if let Some(fluid) = &to.fluid {
        // A fluid without a definition is treated as blocking.
        let blocks_movement = fluids
            .get(fluid.kind)
            .is_none_or(|definition| definition.blocks_movement);
        if blocks_movement {
            return None;
        }

        if params.max_fluid_height < fluid.height {
            return None;
        }
    }

    if params.max_jump < from.height.abs_diff(to.height) {
        return None;
    }

    Some(1)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Fluid, Id, TileSurfaceData, required_constants};
    use pretty_assertions::assert_eq;

    const TILE_GRASS: Id<TileSurfaceData> = required_constants::SURFACE_GRASS;
    const FLUID_WATER: Id<FluidData> = Id::from_name("Water");
    const FLUID_LAVA: Id<FluidData> = Id::from_name("Lava");
    const FLUID_UNDEFINED: Id<FluidData> = Id::from_name("Undefined");

    #[must_use]
    fn fluids() -> Definitions<FluidData> {
        [(FLUID_WATER, "Water", false), (FLUID_LAVA, "Lava", true)]
            .into_iter()
            .map(|(id, name, blocks_movement)| {
                let definition = FluidData {
                    name: name.to_string(),
                    description: String::new(),
                    blocks_movement,
                };
                (id, definition)
            })
            .collect()
    }

    #[must_use]
    fn tile(height: u8, surface: Id<TileSurfaceData>, fluid: Option<Fluid>) -> TileData {
        TileData {
            height,
            surface,
            fluid,
        }
    }

    #[must_use]
    fn params(jump: u8, fluid_height: u8) -> FindPathParams {
        FindPathParams {
            max_distance: 10,
            max_jump: jump,
            max_fluid_height: fluid_height,
        }
    }

    #[test]
    fn flat_terrain_works() {
        let from = tile(1, TILE_GRASS, None);
        let to = tile(1, TILE_GRASS, None);
        let params = params(0, 0);

        let result = cost_inner(&from, &to, &fluids(), &params);
        assert_eq!(Some(1), result);
    }

    #[test]
    fn height_0_tile_fails() {
        let from = tile(1, TILE_GRASS, None);
        let to = tile(0, TILE_GRASS, None);
        let params = params(10, 10);

        let result = cost_inner(&from, &to, &fluids(), &params);
        assert_eq!(None, result);
    }

    #[test]
    fn jumping_works() {
        let from = tile(1, TILE_GRASS, None);
        let to = tile(2, TILE_GRASS, None);
        let params = params(1, 1);

        let result = cost_inner(&from, &to, &fluids(), &params);
        assert_eq!(Some(1), result);
    }

    #[test]
    fn jumping_too_high_fails() {
        let from = tile(1, TILE_GRASS, None);
        let to = tile(3, TILE_GRASS, None);
        let params = params(1, 1);

        let result = cost_inner(&from, &to, &fluids(), &params);
        assert_eq!(None, result);
    }

    #[test]
    fn passing_through_water_works() {
        let from = tile(2, TILE_GRASS, None);
        let to = tile(
            1,
            TILE_GRASS,
            Fluid {
                height: 1,
                kind: FLUID_WATER,
            }
            .into(),
        );

        let params = params(10, 1);

        let result = cost_inner(&from, &to, &fluids(), &params);

        assert_eq!(Some(1), result);
    }

    #[test]
    fn water_too_deep_fails() {
        let from = tile(5, TILE_GRASS, None);
        let to = tile(
            3,
            TILE_GRASS,
            Fluid {
                height: 2,
                kind: FLUID_WATER,
            }
            .into(),
        );

        let params = params(10, 1);

        let result = cost_inner(&from, &to, &fluids(), &params);
        assert_eq!(None, result);
    }

    #[test]
    fn traversing_lava_fails() {
        let from = tile(2, TILE_GRASS, None);
        let to = tile(
            1,
            TILE_GRASS,
            Fluid {
                height: 1,
                kind: FLUID_LAVA,
            }
            .into(),
        );
        let params = params(10, 10);

        let result = cost_inner(&from, &to, &fluids(), &params);
        assert_eq!(None, result);
    }

    #[test]
    fn traversing_undefined_fluid_fails() {
        let from = tile(2, TILE_GRASS, None);
        let to = tile(
            1,
            TILE_GRASS,
            Fluid {
                height: 1,
                kind: FLUID_UNDEFINED,
            }
            .into(),
        );
        let params = params(10, 10);

        let result = cost_inner(&from, &to, &fluids(), &params);
        assert_eq!(None, result);
    }
}
