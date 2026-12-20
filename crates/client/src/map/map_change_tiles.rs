use crate::data::{AllDataManifests, FluidDataManifest, TileSurfaceVisuals};
use crate::load::HexagonMeshes;
use crate::map;
use crate::map::map_spawning::{HexagonMeshComponent, MapTileEntities, MapTileEntityBundle};
use crate::map::{MapState, TileChangedEvent, map_spawning};
use bevy::prelude::*;
use simulation::{GameMap, Hex, TileData};

pub struct MapChangeTilePlugin;
impl Plugin for MapChangeTilePlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Update, update_tile_entity.run_if(in_state(MapState::Ready)));
    }
}

fn update_tile_entity(
    mut commands: Commands,
    map: ResMut<GameMap>,
    mut change_requests: PopulatedMessageReader<TileChangedEvent>,
    meshes: Res<HexagonMeshes>,
    data: AllDataManifests,
    mut tile_entities: ResMut<MapTileEntities>,
    mut tile_transforms: Query<&mut Transform, With<HexagonMeshComponent>>,
) {
    for change_request in change_requests.read() {
        if let Some(entities) = tile_entities.entities.get_mut(&change_request.hex) {
            let Some(surface_data) = data.tiles.visuals.get(&change_request.new_data.surface)
            else {
                error!(
                    "Failed to edit tile: Was unable to find a tile surface with id {:?}.",
                    change_request.new_data.surface
                );
                continue;
            };

            update_sides(
                &mut commands,
                &map,
                &meshes,
                surface_data,
                &change_request.hex,
                &change_request.new_data,
                entities,
            );

            update_top(
                &mut commands,
                surface_data,
                &mut tile_transforms,
                &change_request.hex,
                &change_request.new_data,
                entities,
            );

            update_fluid(
                &mut commands,
                &meshes,
                &mut tile_transforms,
                &change_request.hex,
                &change_request.new_data,
                &data.fluids,
                entities,
            );

            update_fluid_side(
                &mut commands,
                &map,
                &meshes,
                &change_request.hex,
                &change_request.new_data,
                &data.fluids,
                entities,
            );

            // TODO: Neighbor updates should be triggered separately to avoid updating tiles multiple times when editing an area instead of a single tile... if that ever becomes an option.
            for neighbor in change_request.hex.all_neighbors() {
                if let Some(neighbor_data) = map.get_tile(neighbor)
                    && let Some(neighbor_entities) = tile_entities.entities.get_mut(&neighbor)
                {
                    let Some(surface_data) = data.tiles.visuals.get(&neighbor_data.surface) else {
                        error!(
                            "Failed to spawn tile: Was unable to find a tile surface with id {:?}.",
                            change_request.new_data.surface
                        );
                        continue;
                    };

                    update_sides(
                        &mut commands,
                        &map,
                        &meshes,
                        surface_data,
                        &neighbor,
                        neighbor_data,
                        neighbor_entities,
                    );

                    update_fluid_side(
                        &mut commands,
                        &map,
                        &meshes,
                        &neighbor,
                        neighbor_data,
                        &data.fluids,
                        neighbor_entities,
                    );
                }
            }
        } else {
            error!(
                "Was unable to find hex entity at {:?} in map!",
                change_request.hex
            );
        }
    }
}

fn update_sides(
    commands: &mut Commands,
    map: &GameMap,
    meshes: &HexagonMeshes,
    surface: &TileSurfaceVisuals,
    hex: &Hex,
    new_tile_data: &TileData,
    entities: &mut MapTileEntityBundle,
) {
    if let Some(side) = entities.side {
        // Sides still necessary?
        let mut side_commands = commands.entity(side);
        if map_spawning::are_all_neighbors_the_same_height_or_taller(map, new_tile_data, hex) {
            if let Some(mesh) = meshes.columns.get(&new_tile_data.height) {
                side_commands.insert(Mesh3d(mesh.clone()));
                // FIXME: Temporary fix for https://github.com/bevyengine/bevy/issues/4294 and/or https://github.com/aevyrie/bevy_mod_raycast/issues/42
                // TODO: Probably no longer necessary, try out
                // side_commands.remove::<bevy::render::primitives::Aabb>();
            } else {
                error!(
                    "Was unable to find hex mesh for height {}!",
                    new_tile_data.height
                );
            }
            side_commands.insert(MeshMaterial3d(surface.side.clone()));
        } else {
            // side_commands.remove_parent();
            side_commands.despawn();
            entities.side = None;
        }
    } else {
        if map_spawning::are_all_neighbors_the_same_height_or_taller(map, new_tile_data, hex) {
            entities.side = map_spawning::spawn_side(
                commands,
                meshes,
                *hex,
                new_tile_data,
                entities.tile_parent,
                surface,
            )
            .into();
        } else {
            // Do nothing
        }
    }
}

fn update_top(
    commands: &mut Commands,
    surface_data: &TileSurfaceVisuals,
    tile_transforms: &mut Query<&mut Transform, With<HexagonMeshComponent>>,
    hex: &Hex,
    tile_data: &TileData,
    entities: &mut MapTileEntityBundle,
) {
    let mut top_commands = commands.entity(entities.top);
    if let Ok(mut transform) = tile_transforms.get_mut(entities.top) {
        transform.translation = Vec3::new(0.0, map::calculate_tile_height(tile_data.height), 0.0);
    } else {
        error!("Unable to find a transform for the hex top at {:?}", hex);
    }

    top_commands.insert(MeshMaterial3d(
        surface_data.top_material(tile_data.fluid.is_some()).clone(),
    ));
}

fn update_fluid(
    commands: &mut Commands,
    meshes: &HexagonMeshes,
    tile_transforms: &mut Query<&mut Transform, With<HexagonMeshComponent>>,
    hex: &Hex,
    tile_data: &TileData,
    fluid_manifest: &FluidDataManifest,
    entities: &mut MapTileEntityBundle,
) {
    if let Some(fluid) = &tile_data.fluid {
        let Some(fluid_data) = fluid_manifest.visuals.get(&fluid.kind) else {
            error!(
                "Unable to find a fluid with id {:?} for tile {hex:?}",
                fluid.kind
            );
            return;
        };

        if let Some(fluid_entity) = entities.fluid {
            if let Ok(mut transform) = tile_transforms.get_mut(fluid_entity) {
                transform.translation = Vec3::new(
                    0.0,
                    map::calculate_fluid_height(tile_data.height, fluid.height),
                    0.0,
                );
            } else {
                error!("Unable to find a transform for the hex fluid at {:?}", hex);
            }

            commands
                .entity(fluid_entity)
                .insert(MeshMaterial3d(fluid_data.top.clone()));
        } else {
            entities.fluid = map_spawning::spawn_fluid(
                commands,
                meshes,
                *hex,
                tile_data,
                entities.tile_parent,
                fluid,
                fluid_data,
            )
            .into();
        }
    } else {
        if let Some(fluid_entity) = entities.fluid {
            commands
                .entity(fluid_entity)
                // .remove_parent()
                .despawn();
            entities.fluid = None;
        }
    }
}

/// Respawns the sides of the fluid column, since they depend on the neighbors as well.
fn update_fluid_side(
    commands: &mut Commands,
    map: &GameMap,
    meshes: &HexagonMeshes,
    hex: &Hex,
    tile_data: &TileData,
    fluid_manifest: &FluidDataManifest,
    entities: &mut MapTileEntityBundle,
) {
    if let Some(fluid_side) = entities.fluid_side.take() {
        commands.entity(fluid_side).despawn();
    }

    let Some(fluid) = &tile_data.fluid else {
        return;
    };

    let Some(fluid_data) = fluid_manifest.visuals.get(&fluid.kind) else {
        error!(
            "Unable to find a fluid with id {:?} for tile {hex:?}",
            fluid.kind
        );
        return;
    };

    entities.fluid_side = map_spawning::spawn_fluid_side(
        commands,
        meshes,
        map,
        *hex,
        tile_data,
        entities.tile_parent,
        fluid_data,
    );
}
