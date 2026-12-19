use crate::AppState;
use crate::map::MapState;
use crate::map_editor::map_editor_tool::lower_tiles::LowerTiles;
use crate::map_editor::map_editor_tool::paint_tiles::PaintTiles;
use crate::map_editor::map_editor_tool::raise_tiles::RaiseTiles;
use crate::map_editor::map_editor_tool::set_fluid::SetFluid;
use crate::map_editor::map_editor_tool::spawn_positions::SpawnPositionsChange;
use bevy::app::App;
use bevy::prelude::{
    IntoScheduleConfigs, Message, MessageReader, MessageWriter, OnEnter, Plugin, ResMut, Resource,
    Update, in_state, on_message,
};

pub struct MapEditorHistoryPlugin;
impl Plugin for MapEditorHistoryPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<MapEditorHistory>();
        app.add_message::<TrackHistoryAction>();
        app.add_message::<UndoCommand>();
        app.add_message::<RedoCommand>();
        app.add_systems(
            Update,
            (
                on_track_new_history_action.run_if(on_message::<TrackHistoryAction>),
                undo_action.run_if(on_message::<UndoCommand>),
                redo_action.run_if(on_message::<RedoCommand>),
            )
                .run_if(in_state(AppState::MapEditor)),
        );
        // Old actions don't apply to a newly loaded map.
        app.add_systems(OnEnter(MapState::Spawning), clear_history);
    }
}

fn clear_history(mut history: ResMut<MapEditorHistory>) {
    history.undo.clear();
    history.redo.clear();
}

#[derive(Clone)]
pub enum HistoryAction {
    RaiseTiles(RaiseTiles),
    LowerTiles(LowerTiles),
    PaintSurface(PaintTiles),
    SetFluid(SetFluid),
    SpawnPositions(SpawnPositionsChange),
}

#[derive(Resource, Default)]
pub struct MapEditorHistory {
    undo: Vec<HistoryAction>,
    redo: Vec<HistoryAction>,
}

#[derive(Message)]
pub struct TrackHistoryAction(pub HistoryAction);

#[derive(Message, Copy, Clone)]
pub struct UndoCommand;

#[derive(Message, Copy, Clone)]
pub struct RedoCommand;

pub fn on_track_new_history_action(
    mut history: ResMut<MapEditorHistory>,
    mut message_reader: MessageReader<TrackHistoryAction>,
) {
    for action in message_reader.read() {
        history.undo.push(action.0.clone());
        history.redo.clear();
    }
}

pub trait HistoryActionTrait<TSelf, TOther>
where
    TSelf: HistoryActionTrait<TSelf, TOther>,
    TOther: HistoryActionTrait<TOther, TSelf>,
{
    fn reverse(self) -> TOther;
}

impl HistoryAction {
    pub fn reverse(self) -> Self {
        match self {
            HistoryAction::RaiseTiles(action) => HistoryAction::LowerTiles(action.reverse()),
            HistoryAction::LowerTiles(action) => HistoryAction::RaiseTiles(action.reverse()),
            HistoryAction::PaintSurface(action) => HistoryAction::PaintSurface(action.reverse()),
            HistoryAction::SetFluid(action) => HistoryAction::SetFluid(action.reverse()),
            HistoryAction::SpawnPositions(action) => {
                HistoryAction::SpawnPositions(action.reverse())
            }
        }
    }
}

pub fn undo_action(
    mut history: ResMut<MapEditorHistory>,
    mut raise_tiles_writer: MessageWriter<RaiseTiles>,
    mut lower_tiles_writer: MessageWriter<LowerTiles>,
    mut paint_surface_writer: MessageWriter<PaintTiles>,
    mut set_fluid_writer: MessageWriter<SetFluid>,
    mut spawn_positions_writer: MessageWriter<SpawnPositionsChange>,
) {
    let Some(action) = history.undo.pop() else {
        return;
    };

    execute_history_action(
        action.clone(),
        &mut raise_tiles_writer,
        &mut lower_tiles_writer,
        &mut paint_surface_writer,
        &mut set_fluid_writer,
        &mut spawn_positions_writer,
    );

    history.redo.push(action.reverse())
}

pub fn redo_action(
    mut history: ResMut<MapEditorHistory>,
    mut raise_tiles_writer: MessageWriter<RaiseTiles>,
    mut lower_tiles_writer: MessageWriter<LowerTiles>,
    mut paint_surface_writer: MessageWriter<PaintTiles>,
    mut set_fluid_writer: MessageWriter<SetFluid>,
    mut spawn_positions_writer: MessageWriter<SpawnPositionsChange>,
) {
    let Some(action) = history.redo.pop() else {
        return;
    };

    execute_history_action(
        action.clone(),
        &mut raise_tiles_writer,
        &mut lower_tiles_writer,
        &mut paint_surface_writer,
        &mut set_fluid_writer,
        &mut spawn_positions_writer,
    );

    history.undo.push(action.reverse())
}

fn execute_history_action(
    action: HistoryAction,
    raise_tiles_writer: &mut MessageWriter<RaiseTiles>,
    lower_tiles_writer: &mut MessageWriter<LowerTiles>,
    paint_surface_writer: &mut MessageWriter<PaintTiles>,
    set_fluid_writer: &mut MessageWriter<SetFluid>,
    spawn_positions_writer: &mut MessageWriter<SpawnPositionsChange>,
) {
    match action {
        HistoryAction::RaiseTiles(action) => {
            raise_tiles_writer.write(action);
        }
        HistoryAction::LowerTiles(action) => {
            lower_tiles_writer.write(action);
        }
        HistoryAction::PaintSurface(action) => {
            paint_surface_writer.write(action);
        }
        HistoryAction::SetFluid(action) => {
            set_fluid_writer.write(action);
        }
        HistoryAction::SpawnPositions(action) => {
            spawn_positions_writer.write(action);
        }
    };
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::map_editor::map_editor_tool::raise_tiles::RaiseTiles;
    use bevy::prelude::{AppExtStates, NextState};
    use bevy::state::app::StatesPlugin;

    #[test]
    fn loading_a_map_clears_the_history() {
        let mut app = App::new();
        app.add_plugins(StatesPlugin);
        app.init_state::<AppState>();
        app.init_state::<MapState>();
        app.add_plugins(MapEditorHistoryPlugin);

        let action = HistoryAction::RaiseTiles(RaiseTiles {
            positions: Vec::new(),
            before: Vec::new(),
            after: Vec::new(),
        });
        {
            let mut history = app.world_mut().resource_mut::<MapEditorHistory>();
            history.undo.push(action.clone());
            history.redo.push(action);
        }

        app.world_mut()
            .resource_mut::<NextState<MapState>>()
            .set(MapState::Spawning);
        app.update();

        let history = app.world().resource::<MapEditorHistory>();
        assert!(history.undo.is_empty());
        assert!(history.redo.is_empty());
    }
}
