use crate::load::{HexagonMeshes, HighlightMaterials};
use crate::map::map_highlighting::HighlightedTiles;
use crate::map::map_highlighting::active_unit_highlights::{
    ActiveUnitHighlightMarker, ActiveUnitHighlights,
};
use crate::map::map_highlighting::attack_highlights::{AttackHighlightMarker, AttackHighlights};
use crate::map::map_highlighting::cursor_highlights::CursorHighlightMarker;
use crate::map::map_highlighting::path_highlights::{PathHighlightMarker, PathHighlights};
use crate::map::map_highlighting::range_highlights::{RangeHighlightMarker, RangeHighlights};
use crate::map::map_highlighting::spawn_highlights::{
    EnemySpawnHighlightMarker, EnemySpawnHighlights, PlayerSpawnHighlightMarker,
    PlayerSpawnHighlights,
};
use crate::map::map_spawning::MapTileEntities;
use crate::map::{CursorOnTile, MapState};
use bevy::light::NotShadowCaster;
use bevy::prelude::*;

pub struct MapHighlightPlugin;
impl Plugin for MapHighlightPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(
            Update,
            (
                on_highlight_change::<RangeHighlightMarker, RangeHighlights>
                    .run_if(resource_changed_or_removed::<RangeHighlights>),
                on_highlight_change::<PathHighlightMarker, PathHighlights>
                    .run_if(resource_changed_or_removed::<PathHighlights>),
                on_highlight_change::<AttackHighlightMarker, AttackHighlights>
                    .run_if(resource_changed_or_removed::<AttackHighlights>),
                on_highlight_change::<ActiveUnitHighlightMarker, ActiveUnitHighlights>
                    .run_if(resource_changed_or_removed::<ActiveUnitHighlights>),
                on_highlight_change::<CursorHighlightMarker, CursorOnTile>
                    .run_if(resource_changed_or_removed::<CursorOnTile>),
                on_highlight_change::<PlayerSpawnHighlightMarker, PlayerSpawnHighlights>
                    .run_if(resource_changed_or_removed::<PlayerSpawnHighlights>),
                on_highlight_change::<EnemySpawnHighlightMarker, EnemySpawnHighlights>
                    .run_if(resource_changed_or_removed::<EnemySpawnHighlights>),
            )
                // The highlight resources are removed when the map is despawned, together with
                // MapTileEntities. Highlight entities are children of the tiles and despawn with them.
                .run_if(in_state(MapState::Ready)),
        );
        app.add_systems(OnExit(MapState::Ready), clean_up);
    }
}

fn on_highlight_change<
    TMarker: Component + Default,
    THighlightedTileResource: Resource + HighlightedTiles,
>(
    mut commands: Commands,
    existing_highlights: Query<Entity, With<TMarker>>,
    highlighted_tiles: Option<Res<THighlightedTileResource>>,
    hexagon_meshes: Res<HexagonMeshes>,
    cursor_materials: Res<HighlightMaterials>,
    map_tile_entities: Res<MapTileEntities>,
) {
    for entity in existing_highlights.iter() {
        commands.entity(entity).despawn();
    }

    let Some(highlighted_tiles) = highlighted_tiles else {
        return;
    };

    for (hex, material) in highlighted_tiles.tile_materials(&cursor_materials) {
        let Some(tile_entities) = map_tile_entities.entities.get(&hex) else {
            error!("Unable to find MapTileEntityBundle for {hex:?}");
            continue;
        };

        let parent = if let Some(fluid) = tile_entities.fluid {
            fluid
        } else {
            tile_entities.top
        };

        commands.spawn((
            Name::new(format!(
                "{} Highlight [{},{}]",
                THighlightedTileResource::name(),
                hex.x,
                hex.y
            )),
            TMarker::default(),
            Mesh3d(hexagon_meshes.flat.clone()),
            Transform::from_xyz(0.0, THighlightedTileResource::extra_height(), 0.0),
            MeshMaterial3d(material),
            NotShadowCaster,
            ChildOf(parent),
        ));
    }
}

fn clean_up(mut commands: Commands) {
    commands.remove_resource::<CursorOnTile>();
    commands.remove_resource::<RangeHighlights>();
    commands.remove_resource::<AttackHighlights>();
    commands.remove_resource::<ActiveUnitHighlights>();
    commands.remove_resource::<PathHighlights>();
    commands.remove_resource::<PlayerSpawnHighlights>();
    commands.remove_resource::<EnemySpawnHighlights>();
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::state::app::StatesPlugin;
    use hexx::Hex;
    use std::collections::HashMap;

    fn app() -> App {
        let mut app = App::new();
        app.add_plugins(StatesPlugin);
        app.init_state::<MapState>();
        app.insert_resource(HexagonMeshes {
            flat: Handle::default(),
            columns: HashMap::new(),
            fluid_sides: HashMap::new(),
        });
        app.insert_resource(HighlightMaterials {
            cursor: Handle::default(),
            range: Handle::default(),
            range_medium: Handle::default(),
            range_dark: Handle::default(),
            path_dot: Handle::default(),
            attack_range: Handle::default(),
            attack: Handle::default(),
            attack_hovered: Handle::default(),
            active_unit: Handle::default(),
            player_spawn: Handle::default(),
            enemy_spawn: Handle::default(),
        });
        app.add_plugins(MapHighlightPlugin);
        app
    }

    #[test]
    fn despawning_the_map_with_the_cursor_on_a_tile_does_not_panic() {
        let mut app = app();
        let map_parent = app.world_mut().spawn_empty().id();
        app.insert_resource(MapTileEntities {
            map_parent,
            entities: HashMap::new(),
        });
        app.world_mut()
            .resource_mut::<NextState<MapState>>()
            .set(MapState::Ready);
        app.update();

        app.insert_resource(CursorOnTile { hex: Hex::ZERO });
        app.update();

        // What despawn_map does: the tile entities are gone once the map has left Ready.
        app.world_mut().remove_resource::<MapTileEntities>();
        app.world_mut()
            .resource_mut::<NextState<MapState>>()
            .set(MapState::Despawning);
        app.update();
        app.update();

        assert!(app.world().get_resource::<CursorOnTile>().is_none());
    }
}
