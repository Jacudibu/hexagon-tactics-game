use bevy::prelude::{Asset, Resource, TypePath, World};
use leafwing_manifest::manifest::{Manifest, ManifestFormat};
use serde::{Deserialize, Serialize};
use simulation::{BaseStats, Definitions, Id, StatGrowth, UnitRace};

#[derive(Debug, Resource)]
pub struct UnitRaceManifest {
    pub definitions: Definitions<UnitRace>,
}

#[derive(Debug, Serialize, Deserialize, PartialEq)]
pub struct RawUnitRace {
    name: String,
    description: String,
    base_stats: BaseStats,
    /// How much units grow with each level.
    growth: StatGrowth,
    names: Vec<String>,
}

#[derive(Debug, Asset, TypePath, Serialize, Deserialize, PartialEq)]
pub struct RawUnitRaceManifest {
    items: Vec<RawUnitRace>,
}

impl Manifest for UnitRaceManifest {
    type RawManifest = RawUnitRaceManifest;
    type RawItem = RawUnitRace;
    type Item = UnitRace;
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
                let definition = UnitRace {
                    name: raw.name,
                    description: raw.description,
                    base_stats: raw.base_stats,
                    growth: raw.growth,
                    names: raw.names,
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
