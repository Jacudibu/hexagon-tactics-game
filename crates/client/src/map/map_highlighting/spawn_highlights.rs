use crate::load::HighlightMaterials;
use crate::map::map_highlighting::HighlightedTiles;
use bevy::asset::Handle;
use bevy::pbr::StandardMaterial;
use bevy::prelude::{Component, Resource};
use simulation::Hex;

#[derive(Component, Default)]
pub struct PlayerSpawnHighlightMarker;

/// Spawn positions of the player in one set.
#[derive(Debug, Resource, PartialEq, Eq)]
pub struct PlayerSpawnHighlights {
    pub tiles: Vec<Hex>,
}

impl HighlightedTiles for PlayerSpawnHighlights {
    fn tiles(&self) -> impl Iterator<Item = &Hex> {
        self.tiles.iter()
    }

    fn material(materials: &HighlightMaterials) -> Handle<StandardMaterial> {
        materials.player_spawn.clone()
    }

    fn name<'a>() -> &'a str {
        "Player Spawn"
    }
}

#[derive(Component, Default)]
pub struct EnemySpawnHighlightMarker;

/// Spawn positions of enemies in one set.
#[derive(Debug, Resource, PartialEq, Eq)]
pub struct EnemySpawnHighlights {
    pub tiles: Vec<Hex>,
}

impl HighlightedTiles for EnemySpawnHighlights {
    fn tiles(&self) -> impl Iterator<Item = &Hex> {
        self.tiles.iter()
    }

    fn material(materials: &HighlightMaterials) -> Handle<StandardMaterial> {
        materials.enemy_spawn.clone()
    }

    fn name<'a>() -> &'a str {
        "Enemy Spawn"
    }
}
