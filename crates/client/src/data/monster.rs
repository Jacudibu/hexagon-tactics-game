use super::UnitVisuals;
use bevy::prelude::{Asset, Resource, TypePath, World};
use leafwing_manifest::manifest::{Manifest, ManifestFormat};
use serde::{Deserialize, Serialize};
use simulation::{BaseStats, Definitions, Id, Monster, StatGrowth, Threat};
use std::collections::HashMap;
use std::path::PathBuf;

#[derive(Debug, Resource)]
pub struct MonsterManifest {
    pub definitions: Definitions<Monster>,
    pub visuals: HashMap<Id<Monster>, UnitVisuals>,
}

#[derive(Debug, Serialize, Deserialize, PartialEq)]
pub struct RawMonster {
    name: String,
    description: String,
    base_stats: BaseStats,
    /// How much units grow with each level.
    growth: StatGrowth,
    /// How much of a battle's threat budget the monster costs: `base` at level 1, plus `per_level` for
    /// every level above.
    threat: Threat,
    base_attack: u32,
    /// Names of skills in `skills.ron`.
    skills: Vec<String>,
    /// Path of the sprite this monster is shown with, relative to the assets folder.
    sprite: PathBuf,
    /// Path of the sprite corpses are shown with, relative to the assets folder.
    dead_sprite: PathBuf,
}

#[derive(Debug, Asset, TypePath, Serialize, Deserialize, PartialEq)]
pub struct RawMonsterManifest {
    items: Vec<RawMonster>,
}

impl Manifest for MonsterManifest {
    type RawManifest = RawMonsterManifest;
    type RawItem = RawMonster;
    type Item = Monster;
    type ConversionError = std::convert::Infallible;

    const FORMAT: ManifestFormat = ManifestFormat::Ron;

    fn from_raw_manifest(
        raw_manifest: Self::RawManifest,
        world: &mut World,
    ) -> Result<Self, Self::ConversionError> {
        let mut definitions = Definitions::default();
        let mut visuals = HashMap::new();

        for raw in raw_manifest.items {
            let id = Id::from_name(&raw.name);
            visuals.insert(id, UnitVisuals::load(raw.sprite, raw.dead_sprite, world));
            definitions.insert(
                id,
                Monster {
                    name: raw.name,
                    description: raw.description,
                    base_stats: raw.base_stats,
                    growth: raw.growth,
                    threat: raw.threat,
                    base_attack: raw.base_attack,
                    skills: raw.skills.iter().map(|name| Id::from_name(name)).collect(),
                },
            );
        }

        Ok(Self {
            definitions,
            visuals,
        })
    }

    fn get(&self, id: leafwing_manifest::identifier::Id<Self::Item>) -> Option<&Self::Item> {
        self.definitions.get(Id::from_raw(id.raw()))
    }
}
