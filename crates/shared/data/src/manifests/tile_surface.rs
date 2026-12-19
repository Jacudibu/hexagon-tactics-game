use crate::manifests::{RawMaterial, parse_raw_material};
use bevy::pbr::StandardMaterial;
use bevy::prelude::*;
use leafwing_manifest::identifier::Id;
use leafwing_manifest::manifest::{Manifest, ManifestFormat};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

#[derive(Debug)]
pub struct TileSurfaceData {
    pub name: String,
    pub description: String,
    pub top: Handle<StandardMaterial>,
    pub side: Handle<StandardMaterial>,
}

#[derive(Debug, Resource)]
pub struct TileSurfaceDataManifest {
    pub items: HashMap<Id<TileSurfaceData>, TileSurfaceData>,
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
    type Item = TileSurfaceData;
    type ConversionError = std::convert::Infallible;

    const FORMAT: ManifestFormat = ManifestFormat::Ron;

    fn from_raw_manifest(
        raw_manifest: Self::RawManifest,
        world: &mut World,
    ) -> Result<Self, Self::ConversionError> {
        let items: HashMap<_, _> = raw_manifest
            .items
            .into_iter()
            .map(|raw| {
                let id = Id::from_name(&raw.name);

                let item = Self::Item {
                    name: raw.name,
                    description: raw.description,
                    top: parse_raw_material(raw.top, world),
                    side: parse_raw_material(raw.side, world),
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
