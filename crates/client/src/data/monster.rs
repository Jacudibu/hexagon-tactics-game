use bevy::prelude::{Asset, Resource, TypePath, World};
use leafwing_manifest::manifest::{Manifest, ManifestFormat};
use serde::{Deserialize, Serialize};
use simulation::{BaseStats, Definitions, Id, Monster};

#[derive(Debug, Resource)]
pub struct MonsterManifest {
    pub definitions: Definitions<Monster>,
}

#[derive(Debug, Serialize, Deserialize, PartialEq)]
pub struct RawMonster {
    name: String,
    description: String,
    base_stats: BaseStats,
    base_attack: u32,
    /// Names of skills in `skills.ron`.
    skills: Vec<String>,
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
        _world: &mut World,
    ) -> Result<Self, Self::ConversionError> {
        let definitions = raw_manifest
            .items
            .into_iter()
            .map(|raw| {
                let id = Id::from_name(&raw.name);
                let definition = Monster {
                    name: raw.name,
                    description: raw.description,
                    base_stats: raw.base_stats,
                    base_attack: raw.base_attack,
                    skills: raw.skills.iter().map(|name| Id::from_name(name)).collect(),
                };
                (id, definition)
            })
            .collect();

        Ok(Self { definitions })
    }

    fn get(&self, id: leafwing_manifest::identifier::Id<Self::Item>) -> Option<&Self::Item> {
        self.definitions.get(Id::from_raw(id.raw()))
    }
}
