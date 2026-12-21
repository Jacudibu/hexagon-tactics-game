use super::UnitVisuals;
use bevy::prelude::{Asset, Resource, TypePath, World};
use leafwing_manifest::manifest::{Manifest, ManifestFormat};
use serde::{Deserialize, Serialize};
use simulation::{BaseStats, Definitions, Id, StatGrowth, UnitClass};
use std::collections::HashMap;
use std::path::PathBuf;

#[derive(Debug, Resource)]
pub struct UnitClassManifest {
    pub definitions: Definitions<UnitClass>,
    pub visuals: HashMap<Id<UnitClass>, UnitVisuals>,
}

#[derive(Debug, Serialize, Deserialize, PartialEq)]
pub struct RawUnitClass {
    name: String,
    description: String,
    base_stats: BaseStats,
    /// How much units grow with each level.
    growth: StatGrowth,
    /// Name of the weapon in `weapons.ron`.
    starting_weapon: String,
    /// Names of skills in `skills.ron`.
    starting_skills: Vec<String>,
    /// Path of the sprite units of this class are shown with, relative to the assets folder.
    sprite: PathBuf,
    /// Path of the sprite corpses are shown with, relative to the assets folder.
    dead_sprite: PathBuf,
}

#[derive(Debug, Asset, TypePath, Serialize, Deserialize, PartialEq)]
pub struct RawUnitClassManifest {
    items: Vec<RawUnitClass>,
}

impl Manifest for UnitClassManifest {
    type RawManifest = RawUnitClassManifest;
    type RawItem = RawUnitClass;
    type Item = UnitClass;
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
                UnitClass {
                    name: raw.name,
                    description: raw.description,
                    base_stats: raw.base_stats,
                    growth: raw.growth,
                    starting_weapon: Id::from_name(&raw.starting_weapon),
                    starting_skills: raw
                        .starting_skills
                        .iter()
                        .map(|name| Id::from_name(name))
                        .collect(),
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
