use super::manifests::{RawMaterial, parse_raw_material};
use bevy::pbr::StandardMaterial;
use bevy::prelude::*;
use leafwing_manifest::manifest::{Manifest, ManifestFormat};
use serde::{Deserialize, Serialize};
use simulation::{Definitions, Id, TileSurfaceData};
use std::collections::HashMap;

/// The visuals of a [TileSurfaceData].
#[derive(Debug)]
pub struct TileSurfaceVisuals {
    pub top: Handle<StandardMaterial>,
    pub side: Handle<StandardMaterial>,
}

#[derive(Debug, Resource)]
pub struct TileSurfaceDataManifest {
    pub definitions: Definitions<TileSurfaceData>,
    pub visuals: HashMap<Id<TileSurfaceData>, TileSurfaceVisuals>,
}

#[derive(Debug, Serialize, Deserialize, PartialEq)]
pub struct RawTileSurface {
    name: String,
    description: String,
    top: RawMaterial,
    side: RawMaterial,
}

#[derive(Debug, Asset, TypePath, Serialize, Deserialize, PartialEq)]
pub struct RawTileSurfaceManifest {
    items: Vec<RawTileSurface>,
}

impl Manifest for TileSurfaceDataManifest {
    type RawManifest = RawTileSurfaceManifest;
    type RawItem = RawTileSurface;
    type Item = TileSurfaceVisuals;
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
                TileSurfaceVisuals {
                    top: parse_raw_material(raw.top, world),
                    side: parse_raw_material(raw.side, world),
                },
            );
            definitions.insert(
                id,
                TileSurfaceData {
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
