use super::manifests::{RawMaterial, add_tile_material, parse_raw_material};
use crate::tile_material::{TileMaterial, TileOutline};
use bevy::prelude::*;
use leafwing_manifest::manifest::{Manifest, ManifestFormat};
use serde::{Deserialize, Serialize};
use simulation::{Definitions, Id, TileSurfaceData};
use std::collections::HashMap;

/// The visuals of a [TileSurfaceData].
#[derive(Debug)]
pub struct TileSurfaceVisuals {
    pub top: Handle<TileMaterial>,
    /// Like [Self::top], but without an outline, since the fluid surface above gets it instead.
    pub top_under_fluid: Handle<TileMaterial>,
    pub side: Handle<TileMaterial>,
}

impl TileSurfaceVisuals {
    /// The material for the top face of a tile, depending on whether a fluid covers it.
    #[must_use]
    pub fn top_material(&self, has_fluid: bool) -> &Handle<TileMaterial> {
        if has_fluid {
            &self.top_under_fluid
        } else {
            &self.top
        }
    }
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

            let top = parse_raw_material(raw.top, world);
            let side = parse_raw_material(raw.side, world);
            visuals.insert(
                id,
                TileSurfaceVisuals {
                    top: add_tile_material(world, top.clone(), TileOutline::visible()),
                    top_under_fluid: add_tile_material(world, top, TileOutline::hidden()),
                    side: add_tile_material(world, side, TileOutline::visible()),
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
