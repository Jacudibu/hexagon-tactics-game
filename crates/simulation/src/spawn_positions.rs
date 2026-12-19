use hexx::Hex;

/// The side a spawn position belongs to.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum SpawnSide {
    Player,
    Enemy,
}

/// One set of spawn positions on a map, where units are placed before a battle.
///
/// Within a set, a tile is a spawn position for either the player or enemies, never both.
/// The fields are private so that this can't be broken from the outside.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SpawnTiles {
    player: Vec<Hex>,
    enemy: Vec<Hex>,
}

/// Returned by [`SpawnTiles::new`] when a tile is a spawn position for both sides.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TileOnBothSides(pub Hex);

impl SpawnTiles {
    /// Creates a set from the given tiles.
    ///
    /// Fails if a tile is a spawn position for both sides. Duplicates within one side are dropped.
    pub fn new(player: Vec<Hex>, enemy: Vec<Hex>) -> Result<Self, TileOnBothSides> {
        let mut result = Self::default();
        for hex in player {
            result.set_side(hex, Some(SpawnSide::Player));
        }
        for hex in enemy {
            if result.side_of(hex) == Some(SpawnSide::Player) {
                return Err(TileOnBothSides(hex));
            }
            result.set_side(hex, Some(SpawnSide::Enemy));
        }

        Ok(result)
    }

    /// Spawn positions for the player.
    pub fn player(&self) -> &[Hex] {
        &self.player
    }

    /// Spawn positions for enemies.
    pub fn enemy(&self) -> &[Hex] {
        &self.enemy
    }

    /// The spawn positions of the given `side`.
    pub fn tiles(&self, side: SpawnSide) -> &[Hex] {
        match side {
            SpawnSide::Player => &self.player,
            SpawnSide::Enemy => &self.enemy,
        }
    }

    /// The side the tile at `hex` is a spawn position for, or `None` if it isn't one.
    pub fn side_of(&self, hex: Hex) -> Option<SpawnSide> {
        if self.player.contains(&hex) {
            Some(SpawnSide::Player)
        } else if self.enemy.contains(&hex) {
            Some(SpawnSide::Enemy)
        } else {
            None
        }
    }

    /// Makes the tile at `hex` a spawn position for `side`, or no spawn position for `None`.
    ///
    /// A tile marked for the other side switches sides.
    pub fn set_side(&mut self, hex: Hex, side: Option<SpawnSide>) {
        self.player.retain(|x| *x != hex);
        self.enemy.retain(|x| *x != hex);

        match side {
            Some(SpawnSide::Player) => self.player.push(hex),
            Some(SpawnSide::Enemy) => self.enemy.push(hex),
            None => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const A: Hex = Hex::new(0, 0);
    const B: Hex = Hex::new(1, 0);

    #[test]
    fn marking_a_tile_for_the_other_side_switches_it() {
        let mut tiles = SpawnTiles::default();
        tiles.set_side(A, Some(SpawnSide::Player));
        tiles.set_side(A, Some(SpawnSide::Enemy));

        assert_eq!(Some(SpawnSide::Enemy), tiles.side_of(A));
        assert!(tiles.player().is_empty());
        assert_eq!(&[A], tiles.enemy());
    }

    #[test]
    fn a_tile_cannot_be_on_both_sides() {
        assert_eq!(
            Err(TileOnBothSides(A)),
            SpawnTiles::new(vec![A], vec![B, A])
        );
    }

    #[test]
    fn unmarking_removes_the_tile() {
        let mut tiles = SpawnTiles::new(vec![A], vec![B]).unwrap();
        tiles.set_side(A, None);
        tiles.set_side(B, None);

        assert_eq!(SpawnTiles::default(), tiles);
    }

    #[test]
    fn marking_twice_keeps_one_entry() {
        let mut tiles = SpawnTiles::default();
        tiles.set_side(A, Some(SpawnSide::Player));
        tiles.set_side(A, Some(SpawnSide::Player));

        assert_eq!(&[A], tiles.player());
    }
}
