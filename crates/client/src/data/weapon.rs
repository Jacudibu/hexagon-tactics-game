use bevy::prelude::{Asset, Resource, TypePath, World};
use leafwing_manifest::manifest::{Manifest, ManifestFormat};
use serde::{Deserialize, Serialize};
use simulation::{BaseStats, Definitions, Id, Weapon};

#[derive(Debug, Resource)]
pub struct WeaponManifest {
    pub definitions: Definitions<Weapon>,
}

#[derive(Debug, Serialize, Deserialize, PartialEq)]
pub struct RawWeapon {
    name: String,
    description: String,
    base_stats: BaseStats,
    base_attack: u32,
    /// Name of the skill in `skills.ron`.
    basic_attack: String,
}

#[derive(Debug, Asset, TypePath, Serialize, Deserialize, PartialEq)]
pub struct RawWeaponManifest {
    items: Vec<RawWeapon>,
}

impl Manifest for WeaponManifest {
    type RawManifest = RawWeaponManifest;
    type RawItem = RawWeapon;
    type Item = Weapon;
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
                let definition = Weapon {
                    name: raw.name,
                    description: raw.description,
                    base_stats: raw.base_stats,
                    base_attack: raw.base_attack,
                    basic_attack: Id::from_name(&raw.basic_attack),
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
