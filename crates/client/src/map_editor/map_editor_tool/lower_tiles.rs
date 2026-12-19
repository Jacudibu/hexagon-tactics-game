use crate::map::TileChangeRequest;
use crate::map_editor::map_editor_history::{
    HistoryAction, HistoryActionTrait, TrackHistoryAction,
};
use crate::map_editor::map_editor_tool::raise_tiles::RaiseTiles;
use crate::map_editor::map_editor_tool::{MapEditorTool, SelectedTiles};
use crate::map_editor::map_editor_tool::{raise_tiles, register_tool};
use bevy::prelude::*;
use simulation::{GameMap, Hex, TileData};

pub struct LowerTilesPlugin;
impl Plugin for LowerTilesPlugin {
    fn build(&self, app: &mut App) {
        register_tool!(
            app,
            LowerTiles,
            raise_tiles::SetTilesToolData,
            MapEditorTool::LowerTiles,
            lower_tiles,
            apply_lower_tiles
        );
    }
}

#[derive(Message, Clone)]
pub struct LowerTiles {
    pub positions: Vec<Hex>,
    pub before: Vec<u8>,
    pub after: Vec<u8>,
}

impl HistoryActionTrait<LowerTiles, RaiseTiles> for LowerTiles {
    fn reverse(self) -> RaiseTiles {
        RaiseTiles {
            positions: self.positions,
            before: self.after,
            after: self.before,
        }
    }
}

fn lower_tiles(
    mut writer: MessageWriter<LowerTiles>,
    selected_tiles: Res<SelectedTiles>,
    map: Res<GameMap>,
    mut history_writer: MessageWriter<TrackHistoryAction>,
) {
    let mut positions = Vec::new();
    let mut before = Vec::new();
    let mut after = Vec::new();

    for hex in selected_tiles.tiles.iter() {
        let data = map.get_tile_unchecked(*hex);
        if data.height == 1 {
            continue;
        }

        before.push(data.height);
        after.push(data.height - 1);
        positions.push(*hex);
    }

    if positions.is_empty() {
        return;
    }

    let action = LowerTiles {
        positions,
        before,
        after,
    };
    writer.write(action.clone());

    history_writer.write(TrackHistoryAction(
        HistoryAction::LowerTiles(action).reverse(),
    ));
}

fn apply_lower_tiles(
    mut messages: MessageReader<LowerTiles>,
    mut change_requests: MessageWriter<TileChangeRequest>,
    map: Res<GameMap>,
) {
    for message in messages.read() {
        for (pos, height) in message.positions.iter().zip(&message.after) {
            apply_height(&mut change_requests, &map, pos, height);
        }
    }
}

pub fn apply_height(
    change_requests: &mut MessageWriter<TileChangeRequest>,
    map: &GameMap,
    pos: &Hex,
    height: &u8,
) {
    let Some(tile) = map.get_tile(*pos) else {
        error!("Unable to get tile at {pos:?}");
        return;
    };

    change_requests.write(TileChangeRequest {
        hex: *pos,
        new_data: TileData {
            height: *height,
            surface: tile.surface,
            fluid: tile.fluid.clone(),
        },
    });
}
