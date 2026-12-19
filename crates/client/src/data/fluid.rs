use super::manifests::{RawMaterial, parse_raw_material};
use bevy::pbr::StandardMaterial;
use bevy::prelude::*;
use leafwing_manifest::manifest::{Manifest, ManifestFormat};
use serde::{Deserialize, Serialize};
use simulation::{Definitions, FluidData, Id};
use std::collections::HashMap;

/// How a [FluidData] looks.
#[derive(Debug)]
pub struct FluidLook {
    pub top: Handle<StandardMaterial>,
}

#[derive(Debug, Resource)]
pub struct FluidDataManifest {
    pub definitions: Definitions<FluidData>,
    pub looks: HashMap<Id<FluidData>, FluidLook>,
}

#[derive(Debug, Serialize, Deserialize, PartialEq)]
pub struct RawFluid {
    name: String,
    description: String,
    blocks_movement: bool,
    top: RawMaterial,
}

#[derive(Debug, Asset, TypePath, Serialize, Deserialize, PartialEq)]
pub struct RawFluidManifest {
    items: Vec<RawFluid>,
}

impl Manifest for FluidDataManifest {
    type RawManifest = RawFluidManifest;
    type RawItem = RawFluid;
    type Item = FluidLook;
    type ConversionError = std::convert::Infallible;

    const FORMAT: ManifestFormat = ManifestFormat::Ron;

    fn from_raw_manifest(
        raw_manifest: Self::RawManifest,
        world: &mut World,
    ) -> Result<Self, Self::ConversionError> {
        let mut definitions = Definitions::default();
        let mut looks = HashMap::new();

        for raw in raw_manifest.items {
            let id = Id::from_name(&raw.name);

            looks.insert(
                id,
                FluidLook {
                    top: parse_raw_material(raw.top, world),
                },
            );
            definitions.insert(
                id,
                FluidData {
                    name: raw.name,
                    description: raw.description,
                    blocks_movement: raw.blocks_movement,
                },
            );
        }

        Ok(Self { definitions, looks })
    }

    fn get(&self, id: leafwing_manifest::identifier::Id<Self::Item>) -> Option<&Self::Item> {
        self.looks.get(&Id::from_raw(id.raw()))
    }
}
