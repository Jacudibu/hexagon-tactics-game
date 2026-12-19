use crate::map::map_change_requests::MapChangeRequestPlugin;
use crate::map::map_change_tiles::MapChangeTilePlugin;
use crate::map::map_gizmos::MapGizmosPlugin;
use crate::map::map_highlighting::MapHighlightPlugin;
use crate::map::map_spawning::MapSpawningPlugin;
use crate::map::map_tile_picking::MapTilePickingPlugin;
use bevy::app::App;
use bevy::color;
use bevy::prelude::*;

use crate::map::MapState;

/// Takes care of rendering and manipulating interactable, hexagonal maps.
///
/// ### Exposed Messages / Events:
/// - [OnTileClicked] Sent whenever a specific map tile was clicked by the user.
///
/// ### Exposed States:
/// - [MapState] keeps track of whether a map is currently being spawned in, fully active or despawning.
///
/// ### Plugin Interaction
/// - New [simulation::GameMap]s may be spawned by sending a [LoadMapCommand] message.
/// - An existing [simulation::GameMap] may be despawned by sending an [UnloadMapCommand] message.
/// - Tiles of the active [simulation::GameMap] may be manipulated by sending a [TileChangeRequest]
/// - Insert or Remove [map_highlighting] resources to have certain tiles highlighted.
///
/// ### Limitations:
/// -  Since it is registered as a resource, only one [simulation::GameMap] may exist at once.
pub struct MapPlugin;
impl Plugin for MapPlugin {
    fn build(&self, app: &mut App) {
        app.init_state::<MapState>();

        app.add_systems(OnEnter(MapState::Spawning), dev_init);

        app.add_plugins(MapHighlightPlugin);
        app.add_plugins(MapSpawningPlugin);
        app.add_plugins(MapChangeRequestPlugin);
        app.add_plugins(MapChangeTilePlugin);
        app.add_plugins(MapTilePickingPlugin);
        app.add_plugins(MapGizmosPlugin);
    }
}

fn dev_init(mut commands: Commands) {
    commands.insert_resource(GlobalAmbientLight {
        brightness: 500.0,
        color: Color::Srgba(color::palettes::css::ANTIQUE_WHITE),
        affects_lightmapped_meshes: true,
    });

    commands.spawn((
        DirectionalLight {
            illuminance: 7500.0,
            shadow_maps_enabled: true,
            ..Default::default()
        },
        Transform::from_rotation(Quat::from_euler(EulerRot::XYZ, 5.7, 0.3, 0.0)),
        DespawnOnEnter::<MapState>(MapState::Unloaded),
    ));
}
