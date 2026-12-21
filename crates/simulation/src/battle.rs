use crate::{Definitions, GameMap, Id, Monster, Random, SpawnSide, SpawnTiles, TeamId, Unit};
use hexx::Hex;
use std::fmt::{Display, Formatter};

/// The monster every enemy is, for now.
pub const ENEMY_MONSTER: Id<Monster> = Id::from_name("Slime");

/// The fewest enemies a battle starts with, for now.
pub const MIN_ENEMIES: u32 = 1;

/// The most enemies a battle starts with, for now.
pub const MAX_ENEMIES: u32 = 3;

/// Identifies a unit within one [Battle].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct BattleUnitId(usize);

/// A unit taking part in a battle.
#[derive(Debug, Clone, PartialEq)]
pub struct BattleUnit {
    pub unit: Unit,
    /// The squad's units are on the player's team, the monsters on the enemy team.
    pub team: TeamId,
}

/// Where a unit was placed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Placement {
    unit: BattleUnitId,
    hex: Hex,
}

/// One battle on a map: its units, where they stand and the spawn positions they were placed on.
///
/// The battle starts with the enemies placed. The squad units are then placed by the player.
#[derive(Debug, PartialEq)]
#[cfg_attr(feature = "bevy", derive(bevy_ecs::resource::Resource))]
pub struct Battle {
    spawn_tiles: SpawnTiles,
    units: Vec<BattleUnit>,
    /// Every placed unit, in the order it was placed. A tile holds at most one unit.
    ///
    /// A unit removed and placed again moves to the back. Enemies are placed when the battle starts,
    /// so they come before the squad units.
    placements: Vec<Placement>,
}

impl Battle {
    /// Starts a battle on `map` with the `squad`, none of whose units are placed yet.
    ///
    /// Picks a random set of the map's spawn positions, and places [MIN_ENEMIES] to [MAX_ENEMIES]
    /// [ENEMY_MONSTER]s on random enemy spawn positions of that set.
    pub fn start(
        map: &GameMap,
        squad: &[Unit],
        monsters: &Definitions<Monster>,
        random: &mut impl Random,
    ) -> Result<Self, BattleStartError> {
        let spawn_tiles = random
            .choose(&map.spawn_positions)
            .ok_or(BattleStartError::NoSpawnPositions)?
            .clone();

        if spawn_tiles.player().len() < squad.len() {
            return Err(BattleStartError::TooFewPlayerSpawnPositions {
                needed: squad.len(),
                available: spawn_tiles.player().len(),
            });
        }

        let enemy_count = random.between(MIN_ENEMIES, MAX_ENEMIES) as usize;
        if spawn_tiles.enemy().len() < enemy_count {
            return Err(BattleStartError::TooFewEnemySpawnPositions {
                needed: enemy_count,
                available: spawn_tiles.enemy().len(),
            });
        }

        let monster = monsters
            .get(ENEMY_MONSTER)
            .ok_or(BattleStartError::UnknownMonster(ENEMY_MONSTER))?;

        let mut battle = Self {
            spawn_tiles,
            units: Vec::new(),
            placements: Vec::new(),
        };

        let mut free_enemy_positions = battle.spawn_tiles.enemy().to_vec();
        for _ in 0..enemy_count {
            // There are enough positions, as checked above.
            let index = random.below(free_enemy_positions.len() as u32) as usize;
            let hex = free_enemy_positions.swap_remove(index);
            let id = battle.add_unit(Unit::new_monster(ENEMY_MONSTER, monster), TeamId::Enemy);
            battle.placements.push(Placement { unit: id, hex });
        }

        for unit in squad {
            battle.add_unit(unit.clone(), TeamId::Player);
        }

        Ok(battle)
    }

    fn add_unit(&mut self, unit: Unit, team: TeamId) -> BattleUnitId {
        self.units.push(BattleUnit { unit, team });
        BattleUnitId(self.units.len() - 1)
    }

    /// The set of spawn positions this battle uses.
    #[must_use]
    pub fn spawn_tiles(&self) -> &SpawnTiles {
        &self.spawn_tiles
    }

    #[must_use]
    pub fn unit(&self, id: BattleUnitId) -> Option<&BattleUnit> {
        self.units.get(id.0)
    }

    /// Every unit of the battle, placed or not.
    pub fn units(&self) -> impl Iterator<Item = (BattleUnitId, &BattleUnit)> {
        self.units
            .iter()
            .enumerate()
            .map(|(index, unit)| (BattleUnitId(index), unit))
    }

    /// The units of the player's squad that are not placed yet.
    pub fn unplaced_squad_units(&self) -> impl Iterator<Item = (BattleUnitId, &BattleUnit)> {
        self.units()
            .filter(|(id, unit)| unit.team == TeamId::Player && self.position(*id).is_none())
    }

    /// Where the unit stands, or `None` if it is not placed.
    #[must_use]
    pub fn position(&self, id: BattleUnitId) -> Option<Hex> {
        self.placements
            .iter()
            .find(|placement| placement.unit == id)
            .map(|placement| placement.hex)
    }

    /// The unit standing on the tile at `hex`, if any.
    #[must_use]
    pub fn unit_at(&self, hex: Hex) -> Option<BattleUnitId> {
        self.placements
            .iter()
            .find(|placement| placement.hex == hex)
            .map(|placement| placement.unit)
    }

    /// The placed units with their positions, in the order they were placed.
    pub fn placed_units(&self) -> impl Iterator<Item = (BattleUnitId, Hex)> {
        self.placements
            .iter()
            .map(|placement| (placement.unit, placement.hex))
    }

    /// The spawn positions of `side` no unit stands on.
    pub fn free_spawn_positions(&self, side: SpawnSide) -> impl Iterator<Item = Hex> {
        self.spawn_tiles
            .tiles(side)
            .iter()
            .copied()
            .filter(|hex| self.unit_at(*hex).is_none())
    }

    /// Places a squad unit on a free player spawn position. It goes to the back of the placement order.
    ///
    /// Nothing changes if placing fails.
    pub fn place(&mut self, id: BattleUnitId, hex: Hex) -> Result<(), PlacementError> {
        self.check_squad_unit(id)?;
        if self.position(id).is_some() {
            return Err(PlacementError::AlreadyPlaced);
        }
        if self.spawn_tiles.side_of(hex) != Some(SpawnSide::Player) {
            return Err(PlacementError::NotAPlayerSpawnPosition);
        }
        if let Some(occupant) = self.unit_at(hex) {
            return Err(PlacementError::Occupied(occupant));
        }

        self.placements.push(Placement { unit: id, hex });
        Ok(())
    }

    /// Takes a placed squad unit off the map, so it can be placed again. Returns where it stood.
    ///
    /// Nothing changes if removing fails.
    pub fn remove(&mut self, id: BattleUnitId) -> Result<Hex, PlacementError> {
        self.check_squad_unit(id)?;
        let index = self
            .placements
            .iter()
            .position(|placement| placement.unit == id)
            .ok_or(PlacementError::NotPlaced)?;

        Ok(self.placements.remove(index).hex)
    }

    fn check_squad_unit(&self, id: BattleUnitId) -> Result<(), PlacementError> {
        match self.unit(id) {
            None => Err(PlacementError::UnknownUnit),
            Some(unit) if unit.team != TeamId::Player => Err(PlacementError::NotASquadUnit),
            Some(_) => Ok(()),
        }
    }
}

/// Why a battle could not be started. Each case means the map or the data files are not set up properly.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BattleStartError {
    /// The map has no set of spawn positions.
    NoSpawnPositions,
    /// The picked set has fewer player spawn positions than the squad has units.
    TooFewPlayerSpawnPositions { needed: usize, available: usize },
    /// The picked set has fewer enemy spawn positions than there are enemies.
    TooFewEnemySpawnPositions { needed: usize, available: usize },
    /// The enemies' monster is not among the monster definitions.
    UnknownMonster(Id<Monster>),
}

impl Display for BattleStartError {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::NoSpawnPositions => write!(f, "the map has no spawn positions"),
            Self::TooFewPlayerSpawnPositions { needed, available } => write!(
                f,
                "the spawn position set has {available} player spawn positions, but the squad needs {needed}"
            ),
            Self::TooFewEnemySpawnPositions { needed, available } => write!(
                f,
                "the spawn position set has {available} enemy spawn positions, but {needed} enemies need one each"
            ),
            Self::UnknownMonster(monster) => write!(f, "monster {monster:?} is not defined"),
        }
    }
}

impl std::error::Error for BattleStartError {}

/// Why a unit could not be placed or removed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PlacementError {
    /// The battle has no unit with this id.
    UnknownUnit,
    /// Only squad units are placed by the player.
    NotASquadUnit,
    /// The unit already stands on the map. Remove it first.
    AlreadyPlaced,
    /// The unit is not on the map, so it cannot be removed.
    NotPlaced,
    /// The tile is not a player spawn position of the battle's set.
    NotAPlayerSpawnPosition,
    /// Another unit stands on the tile.
    Occupied(BattleUnitId),
}

impl Display for PlacementError {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::UnknownUnit => write!(f, "the battle has no such unit"),
            Self::NotASquadUnit => write!(f, "the unit is not part of the squad"),
            Self::AlreadyPlaced => write!(f, "the unit is already placed"),
            Self::NotPlaced => write!(f, "the unit is not placed"),
            Self::NotAPlayerSpawnPosition => write!(f, "the tile is not a player spawn position"),
            Self::Occupied(unit) => write!(f, "unit {unit:?} already stands on the tile"),
        }
    }
}

impl std::error::Error for PlacementError {}

#[cfg(test)]
mod tests {
    use super::{
        Battle, BattleStartError, BattleUnitId, ENEMY_MONSTER, MAX_ENEMIES, MIN_ENEMIES,
        PlacementError,
    };
    use crate::random::FixedRandom;
    use crate::unit_generation::test_fixtures::TestDefinitions;
    use crate::{
        BaseStats, Definitions, GameMap, Hex, HexagonalMap, Id, Monster, SeededRandom, SpawnSide,
        SpawnTiles, TeamId, TileData, Unit, UnitKind, generate_unit,
    };
    use pretty_assertions::assert_eq;

    fn hexes(coordinates: &[(i32, i32)]) -> Vec<Hex> {
        coordinates.iter().map(|(x, y)| Hex::new(*x, *y)).collect()
    }

    fn spawn_tiles(player: &[(i32, i32)], enemy: &[(i32, i32)]) -> SpawnTiles {
        SpawnTiles::new(hexes(player), hexes(enemy)).unwrap()
    }

    fn map(spawn_positions: Vec<SpawnTiles>) -> GameMap {
        GameMap {
            radius: 5,
            tiles: HexagonalMap::new(Hex::ZERO, 5, |_| TileData {
                height: 1,
                surface: Id::from_name("Grass"),
                fluid: None,
            }),
            spawn_positions,
        }
    }

    /// A set with room for three squad units and the most enemies.
    fn roomy_set(offset: i32) -> SpawnTiles {
        spawn_tiles(
            &[(-2, offset), (-1, offset), (0, offset)],
            &[(1, offset), (2, offset), (3, offset - 1), (2, offset - 1)],
        )
    }

    fn monsters() -> Definitions<Monster> {
        Definitions::from_iter([(
            ENEMY_MONSTER,
            Monster {
                name: "Slime".to_string(),
                description: String::new(),
                base_stats: BaseStats {
                    health: 1,
                    mana: 1,
                    movement: 1,
                    jump: 1,
                    strength: 1,
                    speed: 1,
                },
                base_attack: 1,
                skills: Vec::new(),
            },
        )])
    }

    fn squad(size: usize) -> Vec<Unit> {
        let definitions = TestDefinitions::varied();
        let mut random = SeededRandom::from_seed(3);
        (0..size)
            .map(|_| generate_unit(&mut random, definitions.as_unit_definitions()).unwrap())
            .collect()
    }

    fn start(map: &GameMap, squad_size: usize, random: &mut FixedRandom) -> Battle {
        Battle::start(map, &squad(squad_size), &monsters(), random).unwrap()
    }

    /// A battle on one set with the given spawn positions and one enemy on the first enemy position.
    fn battle(player: &[(i32, i32)], enemy: &[(i32, i32)], squad_size: usize) -> Battle {
        let map = map(vec![spawn_tiles(player, enemy)]);
        // Set 0, one enemy, on enemy position 0.
        start(&map, squad_size, &mut FixedRandom::new([0, 0, 0]))
    }

    fn squad_ids(battle: &Battle) -> Vec<BattleUnitId> {
        battle
            .units()
            .filter(|(_, unit)| unit.team == TeamId::Player)
            .map(|(id, _)| id)
            .collect()
    }

    #[test]
    fn same_seed_picks_same_set_and_places_same_enemies() {
        let map = map(vec![roomy_set(0), roomy_set(-2), roomy_set(2)]);
        let squad = squad(3);

        for seed in 0..20 {
            let first = Battle::start(
                &map,
                &squad,
                &monsters(),
                &mut SeededRandom::from_seed(seed),
            );
            let second = Battle::start(
                &map,
                &squad,
                &monsters(),
                &mut SeededRandom::from_seed(seed),
            );

            assert_eq!(first, second);
        }
    }

    #[test]
    fn battle_uses_drawn_spawn_position_set() {
        let map = map(vec![roomy_set(0), roomy_set(-2), roomy_set(2)]);

        let battle = start(&map, 3, &mut FixedRandom::new([2, 0, 0]));

        assert_eq!(&roomy_set(2), battle.spawn_tiles());
    }

    #[test]
    fn drawn_number_of_slimes_stand_on_drawn_enemy_spawn_positions() {
        let map = map(vec![roomy_set(0)]);
        // Set 0, three enemies, then the remaining enemy positions at index 3, 0 and 0.
        let battle = start(&map, 3, &mut FixedRandom::new([0, 2, 3, 0, 0]));

        let enemies: Vec<(BattleUnitId, Hex)> = battle
            .placed_units()
            .filter(|(id, _)| battle.unit(*id).unwrap().team == TeamId::Enemy)
            .collect();
        let positions: Vec<Hex> = enemies.iter().map(|(_, hex)| *hex).collect();
        let enemy_tiles = roomy_set(0).enemy().to_vec();
        // Removing index 0 moves the last position into its place.
        assert_eq!(
            vec![enemy_tiles[3], enemy_tiles[0], enemy_tiles[2]],
            positions
        );
        for (id, _) in enemies {
            assert_eq!(
                UnitKind::Monster(ENEMY_MONSTER),
                battle.unit(id).unwrap().unit.kind
            );
        }
    }

    #[test]
    fn enemy_count_stays_within_limits() {
        let map = map(vec![roomy_set(0)]);

        for seed in 0..50 {
            let battle = Battle::start(
                &map,
                &squad(3),
                &monsters(),
                &mut SeededRandom::from_seed(seed),
            )
            .unwrap();
            let enemies = battle.placed_units().count() as u32;

            assert!((MIN_ENEMIES..=MAX_ENEMIES).contains(&enemies), "{enemies}");
        }
    }

    #[test]
    fn squad_units_start_unplaced() {
        let squad = squad(3);
        let map = map(vec![roomy_set(0)]);

        let battle =
            Battle::start(&map, &squad, &monsters(), &mut FixedRandom::new([0, 0, 0])).unwrap();

        let unplaced: Vec<Unit> = battle
            .unplaced_squad_units()
            .map(|(_, unit)| unit.unit.clone())
            .collect();
        assert_eq!(squad, unplaced);
    }

    #[test]
    fn squad_units_are_on_the_players_team() {
        let squad = squad(3);
        let map = map(vec![roomy_set(0)]);

        let battle =
            Battle::start(&map, &squad, &monsters(), &mut FixedRandom::new([0, 0, 0])).unwrap();

        let squad_teams: Vec<TeamId> = battle
            .unplaced_squad_units()
            .map(|(_, unit)| unit.team)
            .collect();
        assert_eq!(vec![TeamId::Player; 3], squad_teams);
    }

    #[test]
    fn monsters_are_on_the_enemy_team() {
        let map = map(vec![roomy_set(0)]);
        // Set 0, three enemies.
        let battle = start(&map, 3, &mut FixedRandom::new([0, 2, 0, 0, 0]));

        let monsters: Vec<TeamId> = battle
            .units()
            .filter(|(_, unit)| matches!(unit.unit.kind, UnitKind::Monster(_)))
            .map(|(_, unit)| unit.team)
            .collect();
        assert_eq!(vec![TeamId::Enemy; 3], monsters);
    }

    #[test]
    fn squad_units_are_allies_and_monsters_their_enemies() {
        let battle = battle(&[(0, 0), (1, 0)], &[(0, 2)], 2);
        let units = squad_ids(&battle);
        let enemy = battle.unit_at(Hex::new(0, 2)).unwrap();
        let team = |id| battle.unit(id).unwrap().team;

        assert!(team(units[0]).is_ally_of(team(units[1])));
        assert!(team(units[0]).is_enemy_of(team(enemy)));
        assert!(team(enemy).is_enemy_of(team(units[1])));
    }

    #[test]
    fn map_without_spawn_position_set_is_an_error() {
        let result = Battle::start(
            &map(Vec::new()),
            &squad(3),
            &monsters(),
            &mut FixedRandom::new([0, 0, 0]),
        );

        assert_eq!(Err(BattleStartError::NoSpawnPositions), result);
    }

    #[test]
    fn too_few_player_spawn_positions_for_the_squad_is_an_error() {
        let map = map(vec![spawn_tiles(&[(0, 0), (1, 0)], &[(0, 2)])]);

        let result = Battle::start(
            &map,
            &squad(3),
            &monsters(),
            &mut FixedRandom::new([0, 0, 0]),
        );

        assert_eq!(
            Err(BattleStartError::TooFewPlayerSpawnPositions {
                needed: 3,
                available: 2
            }),
            result
        );
    }

    #[test]
    fn too_few_enemy_spawn_positions_for_the_enemies_is_an_error() {
        let map = map(vec![spawn_tiles(
            &[(0, 0), (1, 0), (2, 0)],
            &[(0, 2), (1, 2)],
        )]);

        // Set 0, three enemies.
        let result = Battle::start(
            &map,
            &squad(3),
            &monsters(),
            &mut FixedRandom::new([0, 2, 0, 0, 0]),
        );

        assert_eq!(
            Err(BattleStartError::TooFewEnemySpawnPositions {
                needed: 3,
                available: 2
            }),
            result
        );
    }

    #[test]
    fn empty_spawn_position_set_is_an_error() {
        let map = map(vec![SpawnTiles::default()]);

        let result = Battle::start(
            &map,
            &squad(3),
            &monsters(),
            &mut FixedRandom::new([0, 0, 0]),
        );

        assert_eq!(
            Err(BattleStartError::TooFewPlayerSpawnPositions {
                needed: 3,
                available: 0
            }),
            result
        );
    }

    #[test]
    fn unknown_enemy_monster_is_an_error() {
        let map = map(vec![roomy_set(0)]);

        let result = Battle::start(
            &map,
            &squad(3),
            &Definitions::default(),
            &mut FixedRandom::new([0, 0, 0]),
        );

        assert_eq!(Err(BattleStartError::UnknownMonster(ENEMY_MONSTER)), result);
    }

    #[test]
    fn placing_a_unit_on_a_free_player_spawn_position_works() {
        let mut battle = battle(&[(0, 0), (1, 0)], &[(0, 2)], 1);
        let unit = squad_ids(&battle)[0];

        battle.place(unit, Hex::new(1, 0)).unwrap();

        assert_eq!(Some(Hex::new(1, 0)), battle.position(unit));
        assert_eq!(Some(unit), battle.unit_at(Hex::new(1, 0)));
        assert_eq!(0, battle.unplaced_squad_units().count());
        assert_eq!(
            vec![Hex::new(0, 0)],
            battle
                .free_spawn_positions(SpawnSide::Player)
                .collect::<Vec<_>>()
        );
    }

    #[test]
    fn placing_a_unit_on_an_occupied_tile_fails() {
        let mut battle = battle(&[(0, 0), (1, 0)], &[(0, 2)], 2);
        let units = squad_ids(&battle);
        battle.place(units[0], Hex::new(0, 0)).unwrap();

        let result = battle.place(units[1], Hex::new(0, 0));

        assert_eq!(Err(PlacementError::Occupied(units[0])), result);
        assert_eq!(None, battle.position(units[1]));
    }

    #[test]
    fn placing_a_unit_on_an_enemy_spawn_position_fails() {
        let mut battle = battle(&[(0, 0)], &[(0, 2), (1, 2)], 1);
        let unit = squad_ids(&battle)[0];

        // The enemy stands on (0, 2), so (1, 2) is a free enemy spawn position.
        let result = battle.place(unit, Hex::new(1, 2));

        assert_eq!(Err(PlacementError::NotAPlayerSpawnPosition), result);
        assert_eq!(None, battle.position(unit));
    }

    #[test]
    fn placing_a_unit_on_a_non_spawn_tile_fails() {
        let mut battle = battle(&[(0, 0)], &[(0, 2)], 1);
        let unit = squad_ids(&battle)[0];

        let result = battle.place(unit, Hex::new(-1, 0));

        assert_eq!(Err(PlacementError::NotAPlayerSpawnPosition), result);
        assert_eq!(None, battle.position(unit));
    }

    #[test]
    fn placing_a_placed_unit_again_fails() {
        let mut battle = battle(&[(0, 0), (1, 0)], &[(0, 2)], 1);
        let unit = squad_ids(&battle)[0];
        battle.place(unit, Hex::new(0, 0)).unwrap();

        let result = battle.place(unit, Hex::new(1, 0));

        assert_eq!(Err(PlacementError::AlreadyPlaced), result);
        assert_eq!(Some(Hex::new(0, 0)), battle.position(unit));
    }

    #[test]
    fn enemies_cannot_be_placed_or_removed() {
        let mut battle = battle(&[(0, 0)], &[(0, 2)], 1);
        let enemy = battle.unit_at(Hex::new(0, 2)).unwrap();

        assert_eq!(
            Err(PlacementError::NotASquadUnit),
            battle.place(enemy, Hex::new(0, 0))
        );
        assert_eq!(Err(PlacementError::NotASquadUnit), battle.remove(enemy));
        assert_eq!(Some(Hex::new(0, 2)), battle.position(enemy));
    }

    #[test]
    fn a_placed_unit_can_be_removed_and_placed_again() {
        let mut battle = battle(&[(0, 0), (1, 0)], &[(0, 2)], 1);
        let unit = squad_ids(&battle)[0];
        battle.place(unit, Hex::new(0, 0)).unwrap();

        assert_eq!(Ok(Hex::new(0, 0)), battle.remove(unit));
        assert_eq!(None, battle.position(unit));
        assert_eq!(None, battle.unit_at(Hex::new(0, 0)));
        assert_eq!(1, battle.unplaced_squad_units().count());

        battle.place(unit, Hex::new(1, 0)).unwrap();
        assert_eq!(Some(Hex::new(1, 0)), battle.position(unit));
    }

    #[test]
    fn removing_an_unplaced_unit_fails() {
        let mut battle = battle(&[(0, 0)], &[(0, 2)], 1);
        let unit = squad_ids(&battle)[0];

        assert_eq!(Err(PlacementError::NotPlaced), battle.remove(unit));
    }

    #[test]
    fn enemies_come_first_in_placement_order() {
        let mut battle = battle(&[(0, 0), (1, 0)], &[(0, 2)], 1);
        let unit = squad_ids(&battle)[0];
        let enemy = battle.unit_at(Hex::new(0, 2)).unwrap();

        battle.place(unit, Hex::new(0, 0)).unwrap();

        let order: Vec<BattleUnitId> = battle.placed_units().map(|(id, _)| id).collect();
        assert_eq!(vec![enemy, unit], order);
    }

    #[test]
    fn a_unit_placed_again_goes_to_the_back_of_the_placement_order() {
        let mut battle = battle(&[(0, 0), (1, 0), (2, 0)], &[(0, 2)], 2);
        let units = squad_ids(&battle);
        let enemy = battle.unit_at(Hex::new(0, 2)).unwrap();
        battle.place(units[0], Hex::new(0, 0)).unwrap();
        battle.place(units[1], Hex::new(1, 0)).unwrap();

        battle.remove(units[0]).unwrap();
        battle.place(units[0], Hex::new(2, 0)).unwrap();

        let order: Vec<BattleUnitId> = battle.placed_units().map(|(id, _)| id).collect();
        assert_eq!(vec![enemy, units[1], units[0]], order);
    }
}
