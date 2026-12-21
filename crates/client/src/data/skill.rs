use bevy::prelude::{Asset, Resource, TypePath, World};
use leafwing_manifest::manifest::{Manifest, ManifestFormat};
use serde::{Deserialize, Serialize};
use simulation::{Definitions, Id, Skill};

#[derive(Debug, Resource)]
pub struct SkillManifest {
    pub definitions: Definitions<Skill>,
}

#[derive(Debug, Serialize, Deserialize, PartialEq)]
pub struct RawSkill {
    name: String,
    description: String,
    ap_cost: u8,
    min_range: u8,
    max_range: u8,
    can_target_enemies: bool,
    can_target_allies: bool,
    can_target_self: bool,
}

#[derive(Debug, Asset, TypePath, Serialize, Deserialize, PartialEq)]
pub struct RawSkillManifest {
    items: Vec<RawSkill>,
}

impl Manifest for SkillManifest {
    type RawManifest = RawSkillManifest;
    type RawItem = RawSkill;
    type Item = Skill;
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
                let definition = Skill {
                    name: raw.name,
                    description: raw.description,
                    ap_cost: raw.ap_cost,
                    min_range: raw.min_range,
                    max_range: raw.max_range,
                    can_target_enemies: raw.can_target_enemies,
                    can_target_allies: raw.can_target_allies,
                    can_target_self: raw.can_target_self,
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
