use crate::AppState;
use bevy::prelude::*;
use simulation::Hex;

pub mod lower_tiles;
pub mod paint_tiles;
pub mod raise_tiles;
pub mod set_fluid;
pub mod spawn_positions;

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Default, SubStates)]
#[source(AppState = AppState::MapEditor)]
pub enum MapEditorTool {
    #[default]
    None,
    RaiseTiles,
    LowerTiles,
    PaintTiles,
    SetFluid,
    SpawnPositions,
}

/// Contains a list of all selected tiles for the ongoing mouse interaction.
#[derive(Resource)]
pub struct SelectedTiles {
    pub tiles: Vec<Hex>,
}

/// Macro to generate the boilerplate for registering a map editor tool.
///
/// Requires a `use bevy::prelude:*` to function painlessly.
macro_rules! register_tool_macro {
    (
        $app:expr,
        $message:ty,
        $tool_data:ty,
        $state:path,
        $use_tool:path,
        $apply_tool:path
    ) => {
        $app.add_message::<$message>();
        $app.init_resource::<$tool_data>();
        $app.add_systems(
            Update,
            $use_tool
                .run_if(on_message::<crate::map_editor::UseToolCommand>)
                .run_if(in_state($state))
                .run_if(in_state(crate::AppState::MapEditor)),
        );
        $app.add_systems(
            Update,
            $apply_tool
                .run_if(on_message::<$message>)
                .run_if(in_state(crate::AppState::MapEditor)),
        );
    };
}

use register_tool_macro as register_tool;
