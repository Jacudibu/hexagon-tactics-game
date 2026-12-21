use bevy::prelude::{Asset, Resource, TypePath, World};
use leafwing_manifest::manifest::{Manifest, ManifestFormat};
use serde::{Deserialize, Serialize};
use simulation::{Definitions, Encounter, EncounterEnemy, Id};

#[derive(Debug, Resource)]
pub struct EncounterManifest {
    pub definitions: Definitions<Encounter>,
}

#[derive(Debug, Serialize, Deserialize, PartialEq)]
pub struct RawEncounterEnemy {
    /// Name of the monster in `monsters.ron`.
    monster: String,
    min_count: u32,
    max_count: u32,
}

#[derive(Debug, Serialize, Deserialize, PartialEq)]
pub struct RawEncounter {
    name: String,
    description: String,
    min_budget: u32,
    /// `None` for no upper limit.
    max_budget: Option<u32>,
    max_level_spread: u32,
    enemies: Vec<RawEncounterEnemy>,
}

#[derive(Debug, Asset, TypePath, Serialize, Deserialize, PartialEq)]
pub struct RawEncounterManifest {
    items: Vec<RawEncounter>,
}

impl Manifest for EncounterManifest {
    type RawManifest = RawEncounterManifest;
    type RawItem = RawEncounter;
    type Item = Encounter;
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
                let definition = Encounter {
                    name: raw.name,
                    description: raw.description,
                    min_budget: raw.min_budget,
                    max_budget: raw.max_budget,
                    max_level_spread: raw.max_level_spread,
                    enemies: raw
                        .enemies
                        .into_iter()
                        .map(|enemy| EncounterEnemy {
                            monster: Id::from_name(&enemy.monster),
                            min_count: enemy.min_count,
                            max_count: enemy.max_count,
                        })
                        .collect(),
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
