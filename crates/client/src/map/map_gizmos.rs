use crate::map::{
    CursorOnTile, HEX_LAYOUT, METERS_PER_TILE_HEIGHT_UNIT, MapState, calculate_fluid_height,
};
use bevy::prelude::*;
use hexx::{GridVertex, HexLayout};
use simulation::GameMap;

pub(in crate::map) struct MapGizmosPlugin;
impl Plugin for MapGizmosPlugin {
    fn build(&self, app: &mut App) {
        app.init_gizmo_group::<CursorGizmos>();
        app.add_systems(Startup, setup_gizmo_config);
        app.add_systems(Update, draw_cursor_gizmos.run_if(in_state(MapState::Ready)));
    }
}

#[derive(Default, Reflect, GizmoConfigGroup)]
struct CursorGizmos;

fn draw_cursor_gizmos(
    cursor: Option<Res<CursorOnTile>>,
    mut gizmos: Gizmos<CursorGizmos>,
    map: Res<GameMap>,
) {
    let Some(cursor) = cursor else {
        return;
    };

    let Some(tile) = map.get_tile(cursor.hex) else {
        error!("Was unable to get map tile at {:?}", cursor.hex);
        return;
    };

    let Some(fluid) = &tile.fluid else {
        return;
    };

    let top_vertices = cursor.hex.all_vertices().map(|x| {
        vertex_coordinates_3d(
            &HEX_LAYOUT,
            x,
            calculate_fluid_height(tile.height, fluid.height),
        )
    });

    let bottom_vertices = cursor.hex.all_vertices().map(|x| {
        vertex_coordinates_3d(
            &HEX_LAYOUT,
            x,
            tile.height as f32 * METERS_PER_TILE_HEIGHT_UNIT,
        )
    });

    gizmos.line(top_vertices[0], bottom_vertices[0], Color::BLACK);
    gizmos.line(top_vertices[1], bottom_vertices[1], Color::BLACK);
    gizmos.line(top_vertices[2], bottom_vertices[2], Color::BLACK);
    gizmos.line(top_vertices[3], bottom_vertices[3], Color::BLACK);
    gizmos.line(top_vertices[4], bottom_vertices[4], Color::BLACK);
    gizmos.line(top_vertices[5], bottom_vertices[5], Color::BLACK);
}

#[must_use]
fn vertex_coordinates_3d(layout: &HexLayout, vertex: GridVertex, height: f32) -> Vec3 {
    let vertex_coordinates = layout.vertex_coordinates(vertex);
    Vec3 {
        x: vertex_coordinates.x,
        y: height,
        z: vertex_coordinates.y,
    }
}

fn setup_gizmo_config(mut config_store: ResMut<GizmoConfigStore>) {
    let line_width = 1.0;

    let (config, _) = config_store.config_mut::<CursorGizmos>();
    config.depth_bias = -0.00001;
    config.line.width = line_width;
    config.line.perspective = true;
}
