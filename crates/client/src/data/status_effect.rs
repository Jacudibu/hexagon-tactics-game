use bevy::prelude::{Asset, Resource, TypePath, World};
use leafwing_manifest::manifest::{Manifest, ManifestFormat};
use serde::{Deserialize, Serialize};
use simulation::{Condition, Definitions, Id, Modifiers, StatusEffect};

#[derive(Debug, Resource)]
pub struct StatusEffectManifest {
    pub definitions: Definitions<StatusEffect>,
}

#[derive(Debug, Serialize, Deserialize, PartialEq)]
pub struct RawStatusEffect {
    name: String,
    description: String,
    #[serde(default)]
    modifiers: Modifiers,
    #[serde(default = "one_charge")]
    charges: u8,
    #[serde(default)]
    consumed_by: Vec<Condition>,
    #[serde(default)]
    broken_by: Vec<Condition>,
}

fn one_charge() -> u8 {
    1
}

#[derive(Debug, Asset, TypePath, Serialize, Deserialize, PartialEq)]
pub struct RawStatusEffectManifest {
    items: Vec<RawStatusEffect>,
}

impl Manifest for StatusEffectManifest {
    type RawManifest = RawStatusEffectManifest;
    type RawItem = RawStatusEffect;
    type Item = StatusEffect;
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
                let definition = StatusEffect {
                    name: raw.name,
                    description: raw.description,
                    modifiers: raw.modifiers,
                    charges: raw.charges,
                    consumed_by: raw.consumed_by,
                    broken_by: raw.broken_by,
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
