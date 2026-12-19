use bevy::prelude::{Asset, Resource, TypePath, World};
use leafwing_manifest::identifier::Id;
use leafwing_manifest::manifest::{Manifest, ManifestFormat};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

#[derive(Debug, PartialEq)]
pub struct UnitRace {
    pub name: String,
    pub description: String,
}

#[derive(Debug, Resource, PartialEq)]
pub struct UnitRaceManifest {
    pub items: HashMap<Id<UnitRace>, UnitRace>,
}

#[derive(Debug, Serialize, Deserialize, PartialEq)]
pub struct RawUnitRace {
    name: String,
    description: String,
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
        let items: HashMap<_, _> = raw_manifest
            .items
            .into_iter()
            .map(|raw| {
                let id = Id::from_name(&raw.name);

                let item = Self::Item {
                    name: raw.name,
                    description: raw.description,
                };

                (id, item)
            })
            .collect();

        Ok(Self { items })
    }

    fn get(&self, id: Id<Self::Item>) -> Option<&Self::Item> {
        self.items.get(&id)
    }
}
