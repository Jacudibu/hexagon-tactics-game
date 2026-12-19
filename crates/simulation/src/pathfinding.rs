#![allow(dead_code)]

use crate::{GameMap, Hex, TileData};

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

    let start = from;
    let path = hexx::algorithms::a_star(from, to, |from, to| cost(from, to, start, map, &params))?;

    // The path includes the start tile, which is not a step.
    let steps = path.len() - 1;
    if steps > params.max_distance as usize {
        return None;
    }

    PathData { path }.into()
}

/// Cost of moving `from` one tile `to` an adjacent one, or `None` if that is not possible.
///
/// The search also asks for the cost of staying on the `start` tile. That is always allowed,
/// so a unit can leave a tile it could not have entered, e.g. after being pushed into deep fluid.
#[must_use]
fn cost(from: Hex, to: Hex, start: Hex, map: &GameMap, params: &FindPathParams) -> Option<u32> {
    let from_tile = map.get_tile(from)?;
    let to_tile = map.get_tile(to)?;

    if from == start && to == start {
        return Some(0);
    }

    cost_inner(from_tile, to_tile, params)
}

#[must_use]
fn cost_inner(from: &TileData, to: &TileData, params: &FindPathParams) -> Option<u32> {
    if to.height == 0 {
        return None;
    }

    if let Some(fluid) = &to.fluid
        && params.max_fluid_height < fluid.height
    {
        return None;
    }

    if params.max_jump < from.height.abs_diff(to.height) {
        return None;
    }

    Some(1)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Fluid, FluidData, Id, TileSurfaceData};
    use hexx::storage::HexagonalMap;
    use pretty_assertions::assert_eq;

    const TILE_GRASS: Id<TileSurfaceData> = Id::from_name("Grass");
    const FLUID_WATER: Id<FluidData> = Id::from_name("Water");
    const FLUID_LAVA: Id<FluidData> = Id::from_name("Lava");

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
                kind: FLUID_WATER,
            }
            .into(),
        );

        let params = params(10, 1);

        let result = cost_inner(&from, &to, &params);
        assert_eq!(None, result);
    }

    #[test]
    fn passing_through_shallow_lava_works() {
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
        assert_eq!(Some(1), result);
    }

    /// A flat map of height 1 tiles, with `overrides` applied on top.
    #[must_use]
    fn map(radius: u8, overrides: &[(Hex, TileData)]) -> GameMap {
        let mut map = GameMap {
            radius,
            tiles: HexagonalMap::new(Hex::ZERO, radius as u32, |_| tile(1, TILE_GRASS, None)),
            spawn_positions: Vec::new(),
        };
        for (hex, data) in overrides {
            *map.get_tile_mut_unchecked(*hex) = data.clone();
        }
        map
    }

    #[must_use]
    fn path_params(max_distance: u8) -> FindPathParams {
        FindPathParams {
            max_distance,
            max_jump: 1,
            max_fluid_height: 1,
        }
    }

    #[must_use]
    fn steps(path: &PathData) -> usize {
        path.path.len() - 1
    }

    #[test]
    fn path_from_edge_tile_works() {
        let map = map(2, &[]);
        let from = Hex::new(2, 0);
        let to = Hex::new(-2, 0);

        let result = find_path(&map, from, to, path_params(10)).expect("path should exist");
        assert_eq!(4, steps(&result));
        assert_eq!(Some(&to), result.path.last());
    }

    #[test]
    fn path_to_off_map_target_fails() {
        let map = map(2, &[]);

        let result = find_path(&map, Hex::ZERO, Hex::new(3, 0), path_params(10));
        assert!(result.is_none());
    }

    #[test]
    fn path_from_off_map_start_fails() {
        let map = map(2, &[]);

        let result = find_path(&map, Hex::new(3, 0), Hex::ZERO, path_params(10));
        assert!(result.is_none());
    }

    /// A wall of height 0 tiles between start and target forces a detour.
    #[must_use]
    fn map_with_wall() -> GameMap {
        let wall = [
            Hex::new(0, -1),
            Hex::new(0, 0),
            Hex::new(0, 1),
            Hex::new(0, 2),
        ]
        .map(|hex| (hex, tile(0, TILE_GRASS, None)));
        map(2, &wall)
    }

    #[test]
    fn path_with_detour_within_max_distance_works() {
        let map = map_with_wall();

        let result = find_path(&map, Hex::new(-1, 0), Hex::new(1, 0), path_params(10))
            .expect("path should exist");
        assert!(steps(&result) > 2);
    }

    #[test]
    fn path_with_detour_beyond_max_distance_fails() {
        let map = map_with_wall();

        // Straight-line distance is 2, but the wall makes the path longer.
        let result = find_path(&map, Hex::new(-1, 0), Hex::new(1, 0), path_params(2));
        assert!(result.is_none());
    }

    #[test]
    fn path_out_of_deep_fluid_works() {
        let deep_water = tile(
            1,
            TILE_GRASS,
            Fluid {
                height: 2,
                kind: FLUID_WATER,
            }
            .into(),
        );
        let map = map(2, &[(Hex::ZERO, deep_water)]);

        let result = find_path(&map, Hex::ZERO, Hex::new(1, 0), path_params(10));
        assert!(result.is_some());
    }

    #[test]
    fn path_into_deep_fluid_fails() {
        let deep_water = tile(
            1,
            TILE_GRASS,
            Fluid {
                height: 2,
                kind: FLUID_WATER,
            }
            .into(),
        );
        let map = map(2, &[(Hex::new(1, 0), deep_water)]);

        let result = find_path(&map, Hex::ZERO, Hex::new(1, 0), path_params(10));
        assert!(result.is_none());
    }
}
