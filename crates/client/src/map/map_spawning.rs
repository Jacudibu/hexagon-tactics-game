use crate::data::{AllDataManifests, FluidVisuals, TileSurfaceVisuals};
use crate::load::HexagonMeshes;
use crate::map::{HEX_LAYOUT, MapState, calculate_fluid_height};
use crate::{AppState, map};
use bevy::light::NotShadowCaster;
use bevy::prelude::*;
use hexx::Hex;
use hexx::storage::{HexStore, HexagonalMap};
use simulation::{Fluid, GameMap, Id, SpawnTiles, TileData, TileSurfaceData};
use std::collections::HashMap;
use std::path::PathBuf;

/// Handles spawning & despawning maps, triggered by sending [LoadMapCommand] and [UnloadMapCommand].
pub struct MapSpawningPlugin;
impl Plugin for MapSpawningPlugin {
    fn build(&self, app: &mut App) {
        app.add_message::<LoadMapCommand>();
        app.add_message::<UnloadMapCommand>();

        app.add_systems(
            PostUpdate,
            (load_map_command_listener, unload_map_command_listener),
        );

        app.add_systems(OnEnter(MapState::Despawning), despawn_map);
        app.add_systems(OnEnter(MapState::Spawning), spawn_map);
        app.add_systems(OnEnter(MapState::Unloaded), on_map_unloaded);
    }
}

/// Send this [Message] to trigger loading a new map.
///
/// If another map is already loaded, it will be despawned before actually loading the specified map.
#[derive(Message, Clone)]
pub enum LoadMapCommand {
    /// A flat map where every tile has the given `surface`.
    Empty {
        radius: u8,
        surface: Id<TileSurfaceData>,
    },
    Path {
        path: PathBuf,
    },
}

/// Send this [Message] to trigger unloading an existing map.
#[derive(Message, Clone)]
pub enum UnloadMapCommand {
    /// Use this if you want to implemented custom logic for what should happen after the map is unloaded.
    /// **You will need to do *something* in [OnEnter]\([MapState::Unloaded]) or else the screen will be empty and boring.**
    _UnloadAndDoNothing,

    /// Transitions [AppState] into the Main Menu after unloading.
    UnloadAndReturnToMainMenu,

    /// Loads a new map after unloading.
    UnloadAndThenLoad { load_command: LoadMapCommand },
}

#[derive(Resource)]
struct ActionAfterMapUnload(UnloadMapCommand);

pub fn load_map_command_listener(
    mut commands: Commands,
    map_state: Res<State<MapState>>,
    mut next_map_state: ResMut<NextState<MapState>>,
    mut message_reader: PopulatedMessageReader<LoadMapCommand>,
    mut unload_writer: MessageWriter<UnloadMapCommand>,
) {
    let Some(message) = message_reader.read().next() else {
        error!("LoadMapCommand queue was empty!");
        return;
    };

    if *map_state != MapState::Unloaded {
        unload_writer.write(UnloadMapCommand::UnloadAndThenLoad {
            load_command: message.clone(),
        });
        return;
    }

    let map = match &message {
        LoadMapCommand::Empty { radius, surface } => GameMap {
            radius: *radius,
            tiles: HexagonalMap::new(Hex::ZERO, *radius as u32, |_hex| TileData {
                surface: *surface,
                height: 1,
                fluid: None,
            }),
            // A new map starts with one empty set, the editor keeps at least one.
            spawn_positions: vec![SpawnTiles::default()],
        },
        LoadMapCommand::Path { path } => match persistence::read_map(path) {
            Ok(map) => map,
            Err(_) => {
                // TODO: user facing error message
                return;
            }
        },
    };

    commands.insert_resource(map);

    next_map_state.set(MapState::Spawning);
}

pub fn unload_map_command_listener(
    mut commands: Commands,
    mut message_reader: PopulatedMessageReader<UnloadMapCommand>,
    mut new_map_state: ResMut<NextState<MapState>>,
) {
    let Some(message) = message_reader.read().next() else {
        error!("UnloadMapCommand queue was empty!");
        return;
    };

    commands.insert_resource(ActionAfterMapUnload(message.clone()));
    new_map_state.set(MapState::Despawning);
}

fn spawn_map(
    mut commands: Commands,
    map: Res<GameMap>,
    meshes: Res<HexagonMeshes>,
    mut new_map_state: ResMut<NextState<MapState>>,
    manifests: AllDataManifests,
) {
    let map_parent = commands
        .spawn((
            Name::new("Map"),
            Transform::default(),
            Visibility::default(),
        ))
        .id();

    let mut entities = HashMap::new();
    for (hex, tile_data) in map.tiles.iter() {
        let pos = HEX_LAYOUT.hex_to_world_pos(hex);

        let Some(surface_data) = manifests.tiles.visuals.get(&tile_data.surface) else {
            error!(
                "Unable to find surface {:?} for tile {hex:?}",
                tile_data.surface
            );
            continue;
        };

        let tile_parent = commands
            .spawn((
                Name::new(format!("Hexagon Tile [{},{}]", hex.x, hex.y)),
                (
                    Transform::from_xyz(pos.x, 0.0, pos.y),
                    Visibility::default(),
                ),
                ChildOf(map_parent),
            ))
            .id();

        let top = commands
            .spawn((
                Name::new(format!("Tile Top [{},{}]", hex.x, hex.y)),
                Transform::from_xyz(0.0, map::calculate_tile_height(tile_data.height), 0.0),
                Mesh3d(meshes.flat.clone()),
                MeshMaterial3d(surface_data.top.clone()),
                Pickable::default(),
                HexagonMeshComponent { hex },
                ChildOf(tile_parent),
            ))
            .id();

        let side = if are_all_neighbors_the_same_height_or_taller(&map, tile_data, &hex) {
            spawn_side(
                &mut commands,
                &meshes,
                hex,
                tile_data,
                tile_parent,
                surface_data,
            )
            .into()
        } else {
            None
        };

        // Missing fluid visuals only leaves out the fluid mesh, the tile itself is still registered.
        let fluid = tile_data.fluid.as_ref().and_then(|fluid| {
            let Some(fluid_data) = manifests.fluids.visuals.get(&fluid.kind) else {
                error!("Unable to find fluid {:?} for tile {hex:?}", fluid.kind);
                return None;
            };

            Some(spawn_fluid(
                &mut commands,
                &meshes,
                hex,
                tile_data,
                tile_parent,
                fluid,
                fluid_data,
            ))
        });

        entities.insert(
            hex,
            MapTileEntityBundle {
                tile_parent,
                top,
                side,
                fluid,
            },
        );
    }

    commands.insert_resource(MapTileEntities {
        map_parent,
        entities,
    });
    new_map_state.set(MapState::Ready);
}

pub fn spawn_side(
    commands: &mut Commands,
    meshes: &HexagonMeshes,
    hex: Hex,
    tile_data: &TileData,
    tile_parent: Entity,
    surface: &TileSurfaceVisuals,
) -> Entity {
    commands
        .spawn((
            Name::new(format!("Tile Side [{},{}]", hex.x, hex.y)),
            Mesh3d(
                meshes
                    .columns
                    .get(&tile_data.height)
                    .expect("Meshes for all heights should exist!")
                    .clone(),
            ),
            MeshMaterial3d(surface.side.clone()),
            Pickable::default(),
            HexagonMeshComponent { hex },
            ChildOf(tile_parent),
        ))
        .id()
}

pub fn spawn_fluid(
    commands: &mut Commands,
    meshes: &HexagonMeshes,
    hex: Hex,
    tile_data: &TileData,
    tile_parent: Entity,
    fluid: &Fluid,
    fluid_data: &FluidVisuals,
) -> Entity {
    commands
        .spawn((
            Name::new(format!("Tile Fluid [{},{}]", hex.x, hex.y)),
            Transform::from_xyz(
                0.0,
                calculate_fluid_height(tile_data.height, fluid.height),
                0.0,
            ),
            Mesh3d(meshes.flat.clone()),
            MeshMaterial3d(fluid_data.top.clone()),
            Pickable::default(),
            NotShadowCaster,
            HexagonMeshComponent { hex },
            ChildOf(tile_parent),
        ))
        .id()
}

fn despawn_map(
    mut commands: Commands,
    entities: Res<MapTileEntities>,
    mut new_map_state: ResMut<NextState<MapState>>,
) {
    commands.entity(entities.map_parent).despawn();

    commands.remove_resource::<GameMap>();
    commands.remove_resource::<MapTileEntities>();

    new_map_state.set(MapState::Unloaded);
}

fn on_map_unloaded(
    mut commands: Commands,
    action: Option<Res<ActionAfterMapUnload>>,
    mut new_app_state: ResMut<NextState<AppState>>,
    mut load_map_command: MessageWriter<LoadMapCommand>,
) {
    let Some(action) = action else {
        return;
    };

    match &action.0 {
        UnloadMapCommand::_UnloadAndDoNothing => {}
        UnloadMapCommand::UnloadAndReturnToMainMenu => new_app_state.set(AppState::MainMenu),
        UnloadMapCommand::UnloadAndThenLoad { load_command } => {
            load_map_command.write(load_command.clone());
        }
    }

    commands.remove_resource::<ActionAfterMapUnload>()
}

pub fn are_all_neighbors_the_same_height_or_taller(
    map: &GameMap,
    tile_data: &TileData,
    hex: &Hex,
) -> bool {
    if tile_data.height == 0 {
        return false;
    }

    hex.all_neighbors()
        .into_iter()
        .any(|x| match map.tiles.get(x) {
            None => true,
            Some(neighbor) => neighbor.height < tile_data.height,
        })
}

#[derive(Debug, Resource)]
pub struct MapTileEntities {
    /// The parent entity of the entire map
    pub map_parent: Entity,

    /// A [HashMap] mapping [Hex] coordinates to the associated [MapTileEntityBundle]
    pub entities: HashMap<Hex, MapTileEntityBundle>,
}

#[derive(Debug)]
pub struct MapTileEntityBundle {
    pub tile_parent: Entity,
    pub top: Entity,
    pub side: Option<Entity>,
    pub fluid: Option<Entity>,
}

/// Attached to all hexagon meshes for picking
#[derive(Component, Debug)]
pub struct HexagonMeshComponent {
    pub hex: Hex,
}
