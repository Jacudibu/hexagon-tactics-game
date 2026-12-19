#![allow(dead_code)]

use data::required_constants::FLUID_LAVA;
use types::{GameMap, Hex, TileData};

pub struct FindPathParams {
    pub max_distance: u8,
    pub max_jump: u8,
    pub max_fluid_height: u8,
}

pub struct PathData {
    path: Vec<Hex>,
}

#[must_use]
pub fn find_path(map: &GameMap, from: Hex, to: Hex, params: FindPathParams) -> Option<PathData> {
    if (params.max_distance as u32) < from.unsigned_distance_to(to) {
        return None;
    }

    let result = hexx::algorithms::a_star(from, to, |from, to| cost(from, to, map, &params))?;

    PathData { path: result }.into()
}

#[must_use]
fn cost(from: Hex, to: Hex, map: &GameMap, params: &FindPathParams) -> Option<u32> {
    cost_inner(
        map.get_tile_unchecked(from),
        map.get_tile_unchecked(to),
        params,
    )
}

#[must_use]
fn cost_inner(from: &TileData, to: &TileData, params: &FindPathParams) -> Option<u32> {
    if to.height == 0 {
        return None;
    }

    if let Some(fluid) = &to.fluid {
        if fluid.kind == FLUID_LAVA {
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
    use data::required_constants::{FLUID_LAVA, FLUID_WATER};
    use data::{Id, TileSurfaceData, required_constants};
    use pretty_assertions::assert_eq;
    use types::Fluid;

    const TILE_GRASS: Id<TileSurfaceData> = required_constants::SURFACE_GRASS;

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

        let result = cost_inner(&from, &to, &params);
        assert_eq!(Some(1), result);
    }

    #[test]
    fn height_0_tile_fails() {
        let from = tile(1, TILE_GRASS, None);
        let to = tile(0, TILE_GRASS, None);
        let params = params(10, 10);

        let result = cost_inner(&from, &to, &params);
        assert_eq!(None, result);
    }

    #[test]
    fn jumping_works() {
        let from = tile(1, TILE_GRASS, None);
        let to = tile(2, TILE_GRASS, None);
        let params = params(1, 1);

        let result = cost_inner(&from, &to, &params);
        assert_eq!(Some(1), result);
    }

    #[test]
    fn jumping_too_high_fails() {
        let from = tile(1, TILE_GRASS, None);
        let to = tile(3, TILE_GRASS, None);
        let params = params(1, 1);

        let result = cost_inner(&from, &to, &params);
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

        let result = cost_inner(&from, &to, &params);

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
                kind: FLUID_LAVA,
            }
            .into(),
        );

        let params = params(10, 1);

        let result = cost_inner(&from, &to, &params);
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

        let result = cost_inner(&from, &to, &params);
        assert_eq!(None, result);
    }
}
