use crate::map;
use crate::map::TileChangeRequest;
use crate::map_editor::map_editor_history::{
    HistoryAction, HistoryActionTrait, TrackHistoryAction,
};
use crate::map_editor::map_editor_tool::lower_tiles::LowerTiles;
use crate::map_editor::map_editor_tool::{
    MapEditorTool, SelectedTiles, lower_tiles, register_tool,
};
use bevy::prelude::*;
use simulation::{GameMap, Hex};

#[derive(Message, Clone)]
pub struct RaiseTiles {
    pub positions: Vec<Hex>,
    pub before: Vec<u8>,
    pub after: Vec<u8>,
}

#[derive(Resource)]
pub struct SetTilesToolData {
    pub _direction: i8,
}

impl Default for SetTilesToolData {
    fn default() -> Self {
        Self { _direction: 1 }
    }
}

impl HistoryActionTrait<RaiseTiles, LowerTiles> for RaiseTiles {
    fn reverse(self) -> LowerTiles {
        LowerTiles {
            positions: self.positions,
            before: self.after,
            after: self.before,
        }
    }
}

pub struct RaiseTilesPlugin;
impl Plugin for RaiseTilesPlugin {
    fn build(&self, app: &mut App) {
        register_tool!(
            app,
            RaiseTiles,
            SetTilesToolData,
            MapEditorTool::RaiseTiles,
            raise_tiles,
            apply_raise_tiles
        );
    }
}

fn raise_tiles(
    mut writer: MessageWriter<RaiseTiles>,
    selected_tiles: Res<SelectedTiles>,
    map: Res<GameMap>,
    mut history_writer: MessageWriter<TrackHistoryAction>,
) {
    let mut positions = Vec::new();
    let mut before = Vec::new();
    let mut after = Vec::new();

    for hex in selected_tiles.tiles.iter() {
        let data = map.get_tile_unchecked(*hex);
        if data.height == map::MAX_HEIGHT {
            continue;
        }

        before.push(data.height);
        after.push(data.height + 1);
        positions.push(*hex);
    }

    if positions.is_empty() {
        return;
    }

    let action = RaiseTiles {
        positions,
        before,
        after,
    };
    writer.write(action.clone());

    history_writer.write(TrackHistoryAction(
        HistoryAction::RaiseTiles(action).reverse(),
    ));
}

fn apply_raise_tiles(
    mut messages: MessageReader<RaiseTiles>,
    mut change_requests: MessageWriter<TileChangeRequest>,
    map: Res<GameMap>,
) {
    for message in messages.read() {
        for (pos, height) in message.positions.iter().zip(&message.after) {
            lower_tiles::apply_height(&mut change_requests, &map, pos, height);
        }
    }
}
