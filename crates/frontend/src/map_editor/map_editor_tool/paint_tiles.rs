use crate::map::TileChangeRequest;
use crate::map_editor::map_editor_history::{
    HistoryAction, HistoryActionTrait, TrackHistoryAction,
};
use crate::map_editor::map_editor_tool::{MapEditorTool, SelectedTiles, register_tool};
use bevy::app::{App, Plugin};
use bevy::prelude::*;
use data::{Id, TileSurfaceData};
use types::{GameMap, Hex, TileData};

#[derive(Message, Clone)]
pub struct PaintTiles {
    pub positions: Vec<Hex>,
    pub before: Vec<Id<TileSurfaceData>>,
    pub after: Vec<Id<TileSurfaceData>>,
}

#[derive(Resource, Default)]
pub struct PaintTilesToolData {
    pub surface: Option<Id<TileSurfaceData>>,
}

impl HistoryActionTrait<PaintTiles, PaintTiles> for PaintTiles {
    fn reverse(self) -> PaintTiles {
        PaintTiles {
            positions: self.positions,
            before: self.after,
            after: self.before,
        }
    }
}

pub struct PaintTilesPlugin;
impl Plugin for PaintTilesPlugin {
    fn build(&self, app: &mut App) {
        register_tool!(
            app,
            PaintTiles,
            PaintTilesToolData,
            MapEditorTool::PaintTiles,
            paint_tiles,
            apply_paint_tiles
        );
    }
}

fn paint_tiles(
    mut writer: MessageWriter<PaintTiles>,
    selected_tiles: Res<SelectedTiles>,
    tool_data: Res<PaintTilesToolData>,
    map: Res<GameMap>,
    mut history_writer: MessageWriter<TrackHistoryAction>,
) {
    let Some(paint_surface_id) = tool_data.surface else {
        info!("Skipping paint request since data is None");
        return;
    };

    let mut positions = Vec::new();
    let mut before = Vec::new();
    let mut after = Vec::new();

    for hex in selected_tiles.tiles.iter() {
        let data = map.get_tile_unchecked(*hex);
        if data.surface == paint_surface_id {
            continue;
        }

        before.push(data.surface);
        after.push(paint_surface_id);
        positions.push(*hex);
    }

    if positions.is_empty() {
        return;
    }

    let action = PaintTiles {
        positions,
        before,
        after,
    };
    writer.write(action.clone());

    history_writer.write(TrackHistoryAction(
        HistoryAction::PaintSurface(action).reverse(),
    ));
}

fn apply_paint_tiles(
    mut messages: MessageReader<PaintTiles>,
    mut change_requests: MessageWriter<TileChangeRequest>,
    map: Res<GameMap>,
) {
    for message in messages.read() {
        for (pos, surface) in message.positions.iter().zip(&message.after) {
            let Some(tile) = map.get_tile(*pos) else {
                error!("Unable to get tile at {pos:?}");
                return;
            };

            change_requests.write(TileChangeRequest {
                hex: *pos,
                new_data: TileData {
                    height: tile.height,
                    surface: *surface,
                    fluid: tile.fluid.clone(),
                },
            });
        }
    }
}
