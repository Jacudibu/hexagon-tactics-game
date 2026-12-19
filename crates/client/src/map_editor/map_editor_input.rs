use crate::AppState;
use crate::map::OnTileClicked;
use crate::map_editor::UseToolCommand;
use crate::map_editor::map_editor_tool::SelectedTiles;
use bevy::prelude::*;

pub struct MapEditorInputPlugin;
impl Plugin for MapEditorInputPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(
            PreUpdate,
            on_tile_clicked
                .run_if(on_message::<OnTileClicked>)
                .run_if(in_state(AppState::MapEditor)),
        );
    }
}

pub fn on_tile_clicked(
    mut commands: Commands,
    mut tile_clicks: MessageReader<OnTileClicked>,
    mut use_tool_commands: MessageWriter<UseToolCommand>,
) {
    let mut tiles = Vec::new();
    for x in tile_clicks.read() {
        tiles.push(x.tile);
    }

    debug_assert!(!tiles.is_empty());

    let selected_tiles = SelectedTiles { tiles };
    commands.insert_resource(selected_tiles);
    use_tool_commands.write(UseToolCommand);
}
