//! Finding the way across a map: heights, fluids and whatever stands on the tiles.

use crate::{GameMap, Hex, TileData};
use std::collections::{HashMap, VecDeque};

/// How a moving unit may use a tile that something stands on. Tiles without an occupant are free.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Occupant {
    /// Can be passed through, but a path cannot end here, e.g. an ally.
    Passable,
    /// Cannot be entered at all, e.g. an enemy.
    Blocking,
}

/// What stands on the tiles of a map, as far as moving across it is concerned.
pub type Occupants = HashMap<Hex, Occupant>;

pub struct FindPathParams<'a> {
    pub max_distance: u32,
    pub max_jump: u8,
    pub max_fluid_height: u8,
    pub occupants: &'a Occupants,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PathData {
    /// Every tile of the path, from the start tile to the target tile.
    path: Vec<Hex>,
}

impl PathData {
    /// Every tile of the path, from the start tile to the target tile.
    #[cfg(test)]
    #[must_use]
    pub fn tiles(&self) -> &[Hex] {
        &self.path
    }

    /// The number of steps from tile to tile. The start tile is not a step.
    #[must_use]
    pub fn steps(&self) -> u32 {
        // A path always holds at least its start tile.
        (self.path.len() - 1) as u32
    }

    #[must_use]
    pub fn into_tiles(self) -> Vec<Hex> {
        self.path
    }
}

/// The shortest path from `from` to `to` within `params.max_distance` steps.
///
/// A path never ends on a tile with an [Occupant] and never passes through a [Occupant::Blocking] one.
#[must_use]
pub fn find_path(map: &GameMap, from: Hex, to: Hex, params: FindPathParams) -> Option<PathData> {
    if params.max_distance < from.unsigned_distance_to(to) {
        return None;
    }
    if to != from && params.occupants.contains_key(&to) {
        return None;
    }

    let start = from;
    let path = hexx::algorithms::a_star(from, to, |from, to| cost(from, to, start, map, &params))?;
    let path = PathData { path };

    if path.steps() > params.max_distance {
        return None;
    }

    Some(path)
}

/// Every tile a path from `from` can end on within `params.max_distance` steps, with the steps of the
/// shortest path there. The same rules as for [find_path] apply. `from` itself is not included.
#[must_use]
pub fn reachable_tiles(map: &GameMap, from: Hex, params: FindPathParams) -> HashMap<Hex, u32> {
    // Every step costs the same, so a breadth-first search finds the shortest paths.
    let mut steps = HashMap::from([(from, 0)]);
    let mut open = VecDeque::from([from]);
    if cost(from, from, from, map, &params).is_none() {
        return HashMap::new();
    }

    while let Some(current) = open.pop_front() {
        let current_steps = steps[&current];
        if current_steps >= params.max_distance {
            continue;
        }
        for neighbor in current.all_neighbors() {
            if steps.contains_key(&neighbor) {
                continue;
            }
            if cost(current, neighbor, from, map, &params).is_some() {
                steps.insert(neighbor, current_steps + 1);
                open.push_back(neighbor);
            }
        }
    }

    steps.retain(|hex, _| *hex != from && !params.occupants.contains_key(hex));
    steps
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

    if params.occupants.get(&to) == Some(&Occupant::Blocking) {
        return None;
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
    use hexx::storage::{HexStore, HexagonalMap};
    use pretty_assertions::assert_eq;
    use std::sync::LazyLock;

    static NO_OCCUPANTS: LazyLock<Occupants> = LazyLock::new(Occupants::new);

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
    fn params(jump: u8, fluid_height: u8) -> FindPathParams<'static> {
        FindPathParams {
            max_distance: 10,
            max_jump: jump,
            max_fluid_height: fluid_height,
            occupants: &NO_OCCUPANTS,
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
    fn path_params(max_distance: u32) -> FindPathParams<'static> {
        path_params_with(max_distance, &NO_OCCUPANTS)
    }

    #[must_use]
    fn path_params_with(max_distance: u32, occupants: &Occupants) -> FindPathParams<'_> {
        FindPathParams {
            max_distance,
            max_jump: 1,
            max_fluid_height: 1,
            occupants,
        }
    }

    #[test]
    fn path_from_edge_tile_works() {
        let map = map(2, &[]);
        let from = Hex::new(2, 0);
        let to = Hex::new(-2, 0);

        let result = find_path(&map, from, to, path_params(10)).expect("path should exist");
        assert_eq!(4, result.steps());
        assert_eq!(Some(&to), result.tiles().last());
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
        assert!(result.steps() > 2);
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

    /// A row of tiles from (-2, 0) to (2, 0) between two rows of height 0 tiles, so the only way
    /// along it is straight through.
    #[must_use]
    fn corridor() -> GameMap {
        let walls: Vec<(Hex, TileData)> = (-2..=2)
            .flat_map(|x| {
                [
                    Hex::new(x, -1),
                    Hex::new(x + 1, -1),
                    Hex::new(x, 1),
                    Hex::new(x - 1, 1),
                ]
            })
            .map(|hex| (hex, tile(0, TILE_GRASS, None)))
            .collect();
        map(3, &walls)
    }

    #[test]
    fn path_never_passes_through_a_blocking_occupant() {
        let map = corridor();
        let blocked = Occupants::from([(Hex::new(0, 0), Occupant::Blocking)]);

        let result = find_path(
            &map,
            Hex::new(-2, 0),
            Hex::new(2, 0),
            path_params_with(20, &blocked),
        );
        assert!(result.is_none());
    }

    #[test]
    fn path_passes_through_a_passable_occupant() {
        let map = corridor();
        let ally = Occupants::from([(Hex::new(0, 0), Occupant::Passable)]);

        let result = find_path(
            &map,
            Hex::new(-2, 0),
            Hex::new(2, 0),
            path_params_with(10, &ally),
        )
        .expect("path should exist");
        assert_eq!(4, result.steps());
        assert!(result.tiles().contains(&Hex::new(0, 0)));
    }

    #[test]
    fn path_never_ends_on_an_occupied_tile() {
        let map = map(2, &[]);

        for occupant in [Occupant::Passable, Occupant::Blocking] {
            let occupants = Occupants::from([(Hex::new(1, 0), occupant)]);
            let result = find_path(
                &map,
                Hex::ZERO,
                Hex::new(1, 0),
                path_params_with(10, &occupants),
            );
            assert!(result.is_none(), "{occupant:?}");
        }
    }

    #[test]
    fn path_walks_around_a_blocking_occupant() {
        let map = map(2, &[]);
        let occupants = Occupants::from([(Hex::new(1, 0), Occupant::Blocking)]);

        let result = find_path(
            &map,
            Hex::ZERO,
            Hex::new(2, 0),
            path_params_with(10, &occupants),
        )
        .expect("path should exist");
        assert_eq!(3, result.steps());
        assert!(!result.tiles().contains(&Hex::new(1, 0)));
    }

    #[test]
    fn path_includes_start_and_target_tiles() {
        let map = map(2, &[]);

        let result =
            find_path(&map, Hex::ZERO, Hex::new(2, 0), path_params(10)).expect("path should exist");
        assert_eq!(&[Hex::ZERO, Hex::new(1, 0), Hex::new(2, 0)], result.tiles());
    }

    /// Tiles at (1, 0) and (2, 0) two blocks above the flat rest of the map.
    #[must_use]
    fn map_with_step() -> GameMap {
        let high = tile(3, TILE_GRASS, None);
        map(2, &[(Hex::new(1, 0), high.clone()), (Hex::new(2, 0), high)])
    }

    #[test]
    fn climbing_higher_than_jump_fails_and_within_jump_works() {
        let map = map_with_step();

        for (jump, reachable) in [(1, false), (2, true)] {
            let params = FindPathParams {
                max_jump: jump,
                ..path_params(10)
            };
            let result = find_path(&map, Hex::ZERO, Hex::new(1, 0), params);
            assert_eq!(reachable, result.is_some(), "jump {jump}");
        }
    }

    #[test]
    fn dropping_lower_than_jump_fails_and_within_jump_works() {
        let map = map_with_step();

        for (jump, reachable) in [(1, false), (2, true)] {
            let params = FindPathParams {
                max_jump: jump,
                ..path_params(10)
            };
            let result = find_path(&map, Hex::new(2, 0), Hex::new(0, -1), params);
            assert_eq!(reachable, result.is_some(), "jump {jump}");
        }
    }

    #[test]
    fn reachable_tiles_are_within_max_distance_with_their_shortest_steps() {
        let map = map(3, &[]);

        let reachable = reachable_tiles(&map, Hex::ZERO, path_params(2));

        // Every tile within two steps on a flat map, without the start tile.
        assert_eq!(18, reachable.len());
        for (hex, steps) in &reachable {
            assert_eq!(Hex::ZERO.unsigned_distance_to(*hex), *steps, "{hex:?}");
        }
    }

    #[test]
    fn reachable_tiles_pass_allies_but_leave_out_occupied_tiles_and_what_lies_behind_enemies() {
        let map = corridor();
        let occupants = Occupants::from([
            (Hex::new(-1, 0), Occupant::Passable),
            (Hex::new(1, 0), Occupant::Blocking),
        ]);

        let reachable = reachable_tiles(&map, Hex::new(-2, 0), path_params_with(10, &occupants));

        assert_eq!(
            HashMap::from([(Hex::new(-3, 0), 1), (Hex::new(0, 0), 2)]),
            reachable
        );
    }

    #[test]
    fn reachable_tiles_agree_with_find_path() {
        let map = map_with_wall();
        let occupants = Occupants::from([
            (Hex::new(-1, 1), Occupant::Passable),
            (Hex::new(1, -1), Occupant::Blocking),
        ]);
        let from = Hex::new(-1, 0);

        let reachable = reachable_tiles(&map, from, path_params_with(6, &occupants));

        for hex in map.tiles.iter().map(|(hex, _)| hex) {
            let path = find_path(&map, from, hex, path_params_with(6, &occupants));
            let expected = path.filter(|_| hex != from).map(|path| path.steps());
            assert_eq!(expected, reachable.get(&hex).copied(), "{hex:?}");
        }
    }
}
