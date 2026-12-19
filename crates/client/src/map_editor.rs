mod map_editor_history;
mod map_editor_input;
mod map_editor_tool;
mod map_editor_ui;

use crate::AppState;
use crate::map::LoadMapCommand;
use crate::map_editor::map_editor_history::MapEditorHistoryPlugin;
use crate::map_editor::map_editor_input::MapEditorInputPlugin;
use crate::map_editor::map_editor_tool::MapEditorTool;
use crate::map_editor::map_editor_tool::lower_tiles::LowerTilesPlugin;
use crate::map_editor::map_editor_tool::paint_tiles::PaintTilesPlugin;
use crate::map_editor::map_editor_tool::raise_tiles::RaiseTilesPlugin;
use crate::map_editor::map_editor_tool::set_fluid::SetFluidPlugin;
use crate::map_editor::map_editor_tool::spawn_positions::SpawnPositionsPlugin;
use crate::map_editor::map_editor_ui::MapEditorUiPlugin;
use bevy::prelude::*;
use simulation::{Id, TileSurfaceData};

/// Map Editor Action Flow
///
/// 1. Pick Tool (Persisted in Resource)
/// 2. Mouse down, start selection    |
/// 3. Mouse drag, update selection   | -> Selection should be fully handled by GameMap eventually
/// 4. Mouse up, finish selection     |
/// 5. Convert selection and tool state into a message
/// 6. Apply action
/// 7. Add action to undo/redo stack
/// 8. Clear tile selection
pub struct MapEditorPlugin;
impl Plugin for MapEditorPlugin {
    fn build(&self, app: &mut App) {
        app.init_state::<MapEditorTool>();
        app.add_message::<UseToolCommand>();

        app.add_plugins(RaiseTilesPlugin);
        app.add_plugins(LowerTilesPlugin);
        app.add_plugins(PaintTilesPlugin);
        app.add_plugins(SetFluidPlugin);
        app.add_plugins(SpawnPositionsPlugin);

        app.add_plugins(MapEditorHistoryPlugin);
        app.add_plugins(MapEditorInputPlugin);
        app.add_plugins(MapEditorUiPlugin);

        app.add_systems(OnEnter(AppState::MapEditor), initialize_map_editor);
    }
}

#[derive(Message)]
pub struct UseToolCommand;

/// Surface of every tile on the empty map the editor starts with.
const STARTING_SURFACE: Id<TileSurfaceData> = Id::from_name("Grass");

fn initialize_map_editor(mut event_writer: MessageWriter<LoadMapCommand>) {
    event_writer.write(LoadMapCommand::Empty {
        radius: 5,
        surface: STARTING_SURFACE,
    });
}

#[cfg(test)]
mod tests {
    use crate::map;
    use bevy::state::app::StatesPlugin;

    #[test]
    fn assemble_map_editor_plugin() {
        let mut app = bevy::prelude::App::new();

        app.add_message::<map::OnTileClicked>();
        app.add_plugins(StatesPlugin);
        app.add_plugins(super::MapEditorPlugin);
        app.update();
    }
}
