use crate::map::map_spawning::HexagonMeshComponent;
use bevy::picking::pointer::{PointerButton, PointerInteraction};
use bevy::prelude::*;
use simulation::Hex;

pub struct MapTilePickingPlugin;
impl Plugin for MapTilePickingPlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins(MeshPickingPlugin);
        app.insert_resource(MeshPickingSettings {
            require_markers: true,
            ray_cast_visibility: RayCastVisibility::VisibleInView,
        });
        app.add_message::<OnTileClicked>();
        app.add_systems(Update, draw_mesh_intersections);
        app.add_systems(
            Update,
            (
                handle_tile_leave.run_if(on_message::<PointerLeave>),
                handle_tile_enter.run_if(on_message::<PointerEnter>),
                handle_tile_click.run_if(on_message::<PointerClick>),
            )
                .chain()
                .in_set(TilePickingSystems),
        );
    }
}

/// Updates [CursorOnTile] and sends [OnTileClicked]. Systems reacting to them in the same frame run after it.
#[derive(SystemSet, Debug, Clone, PartialEq, Eq, Hash)]
pub struct TilePickingSystems;

#[derive(Resource, Debug)]
pub struct CursorOnTile {
    pub hex: Hex,
}

/// Makes an entity stand in for the tile at `hex` when picking: hovering or clicking it
/// counts as hovering or clicking that tile, e.g. for the sprite of a unit standing on it.
#[derive(Component, Debug, Clone, Copy)]
pub struct TilePickingProxy {
    pub hex: Hex,
}

#[derive(Message)]
pub struct OnTileClicked {
    pub tile: Hex,
}

/// The tile a picked entity is, or stands in for.
fn picked_tile(
    entity: Entity,
    tiles: &Query<&HexagonMeshComponent>,
    proxies: &Query<&TilePickingProxy>,
) -> Option<Hex> {
    tiles
        .get(entity)
        .map(|tile| tile.hex)
        .or_else(|_| proxies.get(entity).map(|proxy| proxy.hex))
        .ok()
}

/// A system that draws hit indicators for every pointer.
fn draw_mesh_intersections(pointers: Query<&PointerInteraction>, mut gizmos: Gizmos) {
    for (point, normal) in pointers
        .iter()
        .filter_map(|interaction| interaction.get_nearest_hit())
        .filter_map(|(_entity, hit)| hit.position.zip(hit.normal))
    {
        gizmos.sphere(point, 0.05, bevy::color::palettes::tailwind::RED_500);
        gizmos.arrow(
            point,
            point + normal.normalize() * 0.5,
            bevy::color::palettes::tailwind::PINK_100,
        );
    }
}

fn handle_tile_enter(
    mut commands: Commands,
    mut events: MessageReader<PointerEnter>,
    tiles: Query<&HexagonMeshComponent>,
    proxies: Query<&TilePickingProxy>,
) {
    for pointer in events.read() {
        if let Some(hex) = picked_tile(pointer.entity, &tiles, &proxies) {
            commands.insert_resource(CursorOnTile { hex });
        }
    }
}

fn handle_tile_leave(
    mut commands: Commands,
    mut events: MessageReader<PointerLeave>,
    tiles: Query<&HexagonMeshComponent>,
    proxies: Query<&TilePickingProxy>,
) {
    for pointer in events.read() {
        if picked_tile(pointer.entity, &tiles, &proxies).is_some() {
            commands.remove_resource::<CursorOnTile>();
        }
    }
}

fn handle_tile_click(
    mut events: MessageReader<PointerClick>,
    tiles: Query<&HexagonMeshComponent>,
    proxies: Query<&TilePickingProxy>,
    mut on_tile_clicked: MessageWriter<OnTileClicked>,
) {
    for pointer in events.read() {
        // Right and middle clicks control the camera.
        if pointer.button != PointerButton::Primary {
            continue;
        }

        if let Some(tile) = picked_tile(pointer.entity, &tiles, &proxies) {
            on_tile_clicked.write(OnTileClicked { tile });
        }
    }
}

// // TODO: Tile drag & drop should probably be a toggle-able feature of the map tile picking plugin
// //       Gonna be useful in more situations than just map editing.
// pub fn handle_pointer_down() {
//     // TODO: If we are in paint mode, start paint mode
// }
//
// pub fn handle_pointer_drag() {
//     // TODO: If we are in paint mode, paint more tiles
//     //       This could also just listen to the CursorOnTile resource changes
// }
//
// pub fn handle_pointer_up() {
//     // TODO: Commit paint mode
// }
