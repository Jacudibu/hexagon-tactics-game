use super::manifests::{RawMaterial, add_tile_material, parse_raw_material};
use crate::tile_material::{TileMaterial, TileOutline};
use bevy::prelude::*;
use leafwing_manifest::manifest::{Manifest, ManifestFormat};
use serde::{Deserialize, Serialize};
use simulation::{Definitions, FluidData, Id};
use std::collections::HashMap;

/// The visuals of a [FluidData].
#[derive(Debug)]
pub struct FluidVisuals {
    /// Used for both the fluid surface and the sides of the fluid column.
    pub top: Handle<TileMaterial>,
}

#[derive(Debug, Resource)]
pub struct FluidDataManifest {
    pub definitions: Definitions<FluidData>,
    pub visuals: HashMap<Id<FluidData>, FluidVisuals>,
}

#[derive(Debug, Serialize, Deserialize, PartialEq)]
pub struct RawFluid {
    name: String,
    description: String,
    top: RawMaterial,
}

#[derive(Debug, Asset, TypePath, Serialize, Deserialize, PartialEq)]
pub struct RawFluidManifest {
    items: Vec<RawFluid>,
}

impl Manifest for FluidDataManifest {
    type RawManifest = RawFluidManifest;
    type RawItem = RawFluid;
    type Item = FluidVisuals;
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

            visuals.insert(
                id,
                FluidVisuals {
                    top: {
                        let top = parse_raw_material(raw.top, world);
                        add_tile_material(world, top, TileOutline::visible())
                    },
                },
            );
            definitions.insert(
                id,
                FluidData {
                    name: raw.name,
                    description: raw.description,
                },
            );
        }

        Ok(Self {
            definitions,
            visuals,
        })
    }

    fn get(&self, id: leafwing_manifest::identifier::Id<Self::Item>) -> Option<&Self::Item> {
        self.visuals.get(&Id::from_raw(id.raw()))
    }
}
