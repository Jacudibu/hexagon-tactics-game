use crate::AppState;
use crate::map::{EnemySpawnHighlights, MapState, PlayerSpawnHighlights};
use crate::map_editor::map_editor_history::{HistoryAction, TrackHistoryAction};
use crate::map_editor::map_editor_tool::{MapEditorTool, SelectedTiles, register_tool};
use bevy::prelude::*;
use simulation::{GameMap, Hex, SpawnSide, SpawnTiles};

pub struct SpawnPositionsPlugin;
impl Plugin for SpawnPositionsPlugin {
    fn build(&self, app: &mut App) {
        register_tool!(
            app,
            SpawnPositionsChange,
            SpawnPositionsToolData,
            MapEditorTool::SpawnPositions,
            toggle_spawn_positions,
            apply_spawn_positions_change
        );

        app.add_message::<SpawnSetCommand>();
        app.add_systems(
            Update,
            on_spawn_set_command
                .run_if(on_message::<SpawnSetCommand>)
                .run_if(in_state(AppState::MapEditor))
                .before(apply_spawn_positions_change),
        );
        // A newly loaded map starts with its first set selected.
        app.add_systems(OnEnter(MapState::Spawning), reset_selected_set);

        app.add_systems(
            Update,
            update_spawn_highlights
                .after(apply_spawn_positions_change)
                .run_if(in_state(MapEditorTool::SpawnPositions))
                .run_if(in_state(MapState::Ready)),
        );
        app.add_systems(
            OnExit(MapEditorTool::SpawnPositions),
            remove_spawn_highlights,
        );
    }
}

/// The settings of the spawn position tool.
///
/// The selected set is changed through [`SpawnPositionsChange`] only, so undo and redo restore it.
/// The selected side is a plain setting and not part of the history.
#[derive(Resource)]
pub struct SpawnPositionsToolData {
    pub selected_set: usize,
    pub side: SpawnSide,
}

impl Default for SpawnPositionsToolData {
    fn default() -> Self {
        Self {
            selected_set: 0,
            side: SpawnSide::Player,
        }
    }
}

/// Sent by the set buttons of the spawn position tool.
#[derive(Message, Clone, Copy, Debug, PartialEq, Eq)]
pub enum SpawnSetCommand {
    Select(usize),
    Add,
    Remove,
}

/// A change to the spawn positions of the map, or to the selected set.
///
/// Every variant stores what is needed to reverse it.
#[derive(Message, Clone, Debug, PartialEq)]
pub enum SpawnPositionsChange {
    /// Sets the side of each tile in `positions` within the set at index `set`.
    SetSides {
        set: usize,
        positions: Vec<Hex>,
        before: Vec<Option<SpawnSide>>,
        after: Vec<Option<SpawnSide>>,
    },
    SelectSet {
        before: usize,
        after: usize,
    },
    /// Inserts `tiles` as a set at `index` and selects it.
    InsertSet {
        index: usize,
        tiles: SpawnTiles,
        selected_before: usize,
    },
    /// Removes the set at `index`, which holds `tiles`, and selects `selected_after`.
    RemoveSet {
        index: usize,
        tiles: SpawnTiles,
        selected_after: usize,
    },
}

impl SpawnPositionsChange {
    #[must_use]
    pub fn reverse(self) -> Self {
        match self {
            Self::SetSides {
                set,
                positions,
                before,
                after,
            } => Self::SetSides {
                set,
                positions,
                before: after,
                after: before,
            },
            Self::SelectSet { before, after } => Self::SelectSet {
                before: after,
                after: before,
            },
            Self::InsertSet {
                index,
                tiles,
                selected_before,
            } => Self::RemoveSet {
                index,
                tiles,
                selected_after: selected_before,
            },
            Self::RemoveSet {
                index,
                tiles,
                selected_after,
            } => Self::InsertSet {
                index,
                tiles,
                selected_before: selected_after,
            },
        }
    }

    /// Applies this change to the `spawn_positions` of a map and the `selected_set` of the tool.
    pub fn apply(&self, spawn_positions: &mut Vec<SpawnTiles>, selected_set: &mut usize) {
        match self {
            Self::SetSides {
                set,
                positions,
                after,
                ..
            } => {
                let Some(set) = spawn_positions.get_mut(*set) else {
                    error!("Unable to find spawn position set {set}");
                    return;
                };
                for (hex, side) in positions.iter().zip(after) {
                    set.set_side(*hex, *side);
                }
            }
            Self::SelectSet { after, .. } => {
                *selected_set = *after;
            }
            Self::InsertSet { index, tiles, .. } => {
                if *index > spawn_positions.len() {
                    error!("Unable to insert spawn position set at {index}");
                    return;
                }
                spawn_positions.insert(*index, tiles.clone());
                *selected_set = *index;
            }
            Self::RemoveSet {
                index,
                selected_after,
                ..
            } => {
                if *index >= spawn_positions.len() {
                    error!("Unable to remove spawn position set {index}");
                    return;
                }
                spawn_positions.remove(*index);
                *selected_set = *selected_after;
            }
        }
    }
}

/// The change for clicking `tiles` with the tool, or `None` if nothing would change.
///
/// Each tile is toggled for `side` in the selected set: a tile marked for `side` is unmarked,
/// any other tile is marked for `side`, which switches tiles marked for the other side.
#[must_use]
pub fn toggle_tiles(
    tiles: &[Hex],
    side: SpawnSide,
    selected_set: usize,
    spawn_positions: &[SpawnTiles],
) -> Option<SpawnPositionsChange> {
    let set = spawn_positions.get(selected_set)?;

    let mut positions = Vec::new();
    let mut before = Vec::new();
    let mut after = Vec::new();
    for hex in tiles {
        if positions.contains(hex) {
            continue;
        }

        let current = set.side_of(*hex);
        positions.push(*hex);
        before.push(current);
        after.push(if current == Some(side) {
            None
        } else {
            Some(side)
        });
    }

    if positions.is_empty() {
        return None;
    }

    Some(SpawnPositionsChange::SetSides {
        set: selected_set,
        positions,
        before,
        after,
    })
}

/// The change for a set button, or `None` if nothing would change.
#[must_use]
pub fn set_command_change(
    command: SpawnSetCommand,
    selected_set: usize,
    spawn_positions: &[SpawnTiles],
) -> Option<SpawnPositionsChange> {
    match command {
        SpawnSetCommand::Select(index) => {
            if index == selected_set || index >= spawn_positions.len() {
                return None;
            }
            Some(SpawnPositionsChange::SelectSet {
                before: selected_set,
                after: index,
            })
        }
        SpawnSetCommand::Add => Some(SpawnPositionsChange::InsertSet {
            index: spawn_positions.len(),
            tiles: SpawnTiles::default(),
            selected_before: selected_set,
        }),
        SpawnSetCommand::Remove => {
            // A map keeps at least one set.
            if spawn_positions.len() <= 1 {
                return None;
            }
            let tiles = spawn_positions.get(selected_set)?.clone();
            Some(SpawnPositionsChange::RemoveSet {
                index: selected_set,
                tiles,
                // The set before it, or the next one, which moves to index 0, if it was the first.
                selected_after: selected_set.saturating_sub(1),
            })
        }
    }
}

fn toggle_spawn_positions(
    mut writer: MessageWriter<SpawnPositionsChange>,
    selected_tiles: Res<SelectedTiles>,
    tool_data: Res<SpawnPositionsToolData>,
    map: Res<GameMap>,
    mut history_writer: MessageWriter<TrackHistoryAction>,
) {
    let Some(change) = toggle_tiles(
        &selected_tiles.tiles,
        tool_data.side,
        tool_data.selected_set,
        &map.spawn_positions,
    ) else {
        return;
    };

    write_change(change, &mut writer, &mut history_writer);
}

fn on_spawn_set_command(
    mut commands: MessageReader<SpawnSetCommand>,
    mut writer: MessageWriter<SpawnPositionsChange>,
    tool_data: Res<SpawnPositionsToolData>,
    map: Res<GameMap>,
    mut history_writer: MessageWriter<TrackHistoryAction>,
) {
    // Changes are applied later, so only one command per frame can be based on the current state.
    let Some(command) = commands.read().last() else {
        return;
    };

    let Some(change) = set_command_change(*command, tool_data.selected_set, &map.spawn_positions)
    else {
        return;
    };

    write_change(change, &mut writer, &mut history_writer);
}

fn write_change(
    change: SpawnPositionsChange,
    writer: &mut MessageWriter<SpawnPositionsChange>,
    history_writer: &mut MessageWriter<TrackHistoryAction>,
) {
    writer.write(change.clone());
    history_writer.write(TrackHistoryAction(HistoryAction::SpawnPositions(
        change.reverse(),
    )));
}

fn apply_spawn_positions_change(
    mut messages: MessageReader<SpawnPositionsChange>,
    mut map: ResMut<GameMap>,
    mut tool_data: ResMut<SpawnPositionsToolData>,
) {
    for change in messages.read() {
        change.apply(&mut map.spawn_positions, &mut tool_data.selected_set);
    }
}

/// Highlights the selected set while the tool is active.
///
/// Resources are only replaced when the tiles differ, so highlights aren't respawned every frame.
fn update_spawn_highlights(
    mut commands: Commands,
    map: Res<GameMap>,
    tool_data: Res<SpawnPositionsToolData>,
    player_highlights: Option<Res<PlayerSpawnHighlights>>,
    enemy_highlights: Option<Res<EnemySpawnHighlights>>,
) {
    let set = map.spawn_positions.get(tool_data.selected_set);
    let tiles = |side| set.map_or_else(Vec::new, |set| set.tiles(side).to_vec());

    let player = PlayerSpawnHighlights {
        tiles: tiles(SpawnSide::Player),
    };
    if player_highlights.as_deref() != Some(&player) {
        commands.insert_resource(player);
    }

    let enemy = EnemySpawnHighlights {
        tiles: tiles(SpawnSide::Enemy),
    };
    if enemy_highlights.as_deref() != Some(&enemy) {
        commands.insert_resource(enemy);
    }
}

fn remove_spawn_highlights(mut commands: Commands) {
    commands.remove_resource::<PlayerSpawnHighlights>();
    commands.remove_resource::<EnemySpawnHighlights>();
}

fn reset_selected_set(mut tool_data: ResMut<SpawnPositionsToolData>) {
    tool_data.selected_set = 0;
}

#[cfg(test)]
mod tests {
    use super::*;

    const A: Hex = Hex::new(0, 0);
    const B: Hex = Hex::new(1, 0);

    /// The spawn positions of a map and the selected set, as changed by the tool.
    #[derive(Clone, Debug, PartialEq)]
    struct State {
        spawn_positions: Vec<SpawnTiles>,
        selected_set: usize,
    }

    impl State {
        fn new(spawn_positions: Vec<SpawnTiles>, selected_set: usize) -> Self {
            Self {
                spawn_positions,
                selected_set,
            }
        }

        fn apply(&mut self, change: &SpawnPositionsChange) {
            change.apply(&mut self.spawn_positions, &mut self.selected_set);
        }

        fn toggle(&self, tiles: &[Hex], side: SpawnSide) -> SpawnPositionsChange {
            toggle_tiles(tiles, side, self.selected_set, &self.spawn_positions)
                .expect("toggling should change something")
        }

        fn set_command(&self, command: SpawnSetCommand) -> SpawnPositionsChange {
            set_command_change(command, self.selected_set, &self.spawn_positions)
                .expect("command should change something")
        }
    }

    #[must_use]
    fn set(player: &[Hex], enemy: &[Hex]) -> SpawnTiles {
        SpawnTiles::new(player.to_vec(), enemy.to_vec()).unwrap()
    }

    /// Applies `change` to `before`, checks the result against `expected`,
    /// then checks that undo restores `before` and redo restores `expected`.
    fn assert_undo_redo(before: State, change: SpawnPositionsChange, expected: State) {
        let mut state = before.clone();
        state.apply(&change);
        assert_eq!(expected, state, "applying");

        let undo = change.reverse();
        state.apply(&undo);
        assert_eq!(before, state, "undo");

        let redo = undo.reverse();
        state.apply(&redo);
        assert_eq!(expected, state, "redo");
    }

    #[test]
    fn marking_can_be_undone_and_redone() {
        let before = State::new(vec![set(&[], &[])], 0);
        let change = before.toggle(&[A], SpawnSide::Player);

        assert_undo_redo(before, change, State::new(vec![set(&[A], &[])], 0));
    }

    #[test]
    fn unmarking_can_be_undone_and_redone() {
        let before = State::new(vec![set(&[A], &[B])], 0);
        let change = before.toggle(&[B], SpawnSide::Enemy);

        assert_undo_redo(before, change, State::new(vec![set(&[A], &[])], 0));
    }

    #[test]
    fn switching_sides_can_be_undone_and_redone() {
        let before = State::new(vec![set(&[A], &[])], 0);
        let change = before.toggle(&[A], SpawnSide::Enemy);

        assert_undo_redo(before, change, State::new(vec![set(&[], &[A])], 0));
    }

    #[test]
    fn toggling_only_changes_the_selected_set() {
        let before = State::new(vec![set(&[A], &[]), set(&[], &[])], 1);
        let change = before.toggle(&[A], SpawnSide::Player);

        assert_undo_redo(
            before,
            change,
            State::new(vec![set(&[A], &[]), set(&[A], &[])], 1),
        );
    }

    #[test]
    fn selecting_a_set_can_be_undone_and_redone() {
        let before = State::new(vec![set(&[], &[]), set(&[], &[])], 0);
        let change = before.set_command(SpawnSetCommand::Select(1));

        assert_undo_redo(
            before,
            change,
            State::new(vec![set(&[], &[]), set(&[], &[])], 1),
        );
    }

    #[test]
    fn selecting_the_selected_set_changes_nothing() {
        let state = State::new(vec![set(&[], &[]), set(&[], &[])], 1);
        assert_eq!(
            None,
            set_command_change(SpawnSetCommand::Select(1), 1, &state.spawn_positions)
        );
    }

    #[test]
    fn adding_a_set_can_be_undone_and_redone() {
        let before = State::new(vec![set(&[A], &[])], 0);
        let change = before.set_command(SpawnSetCommand::Add);

        assert_undo_redo(
            before,
            change,
            State::new(vec![set(&[A], &[]), set(&[], &[])], 1),
        );
    }

    #[test]
    fn removing_a_set_can_be_undone_and_redone() {
        let before = State::new(vec![set(&[A], &[]), set(&[], &[B]), set(&[B], &[])], 1);
        let change = before.set_command(SpawnSetCommand::Remove);

        assert_undo_redo(
            before,
            change,
            State::new(vec![set(&[A], &[]), set(&[B], &[])], 0),
        );
    }

    #[test]
    fn removing_the_first_set_selects_the_next_one() {
        let before = State::new(vec![set(&[A], &[]), set(&[], &[B])], 0);
        let change = before.set_command(SpawnSetCommand::Remove);

        assert_undo_redo(before, change, State::new(vec![set(&[], &[B])], 0));
    }

    #[test]
    fn the_last_set_cannot_be_removed() {
        let state = State::new(vec![set(&[A], &[])], 0);
        assert_eq!(
            None,
            set_command_change(SpawnSetCommand::Remove, 0, &state.spawn_positions)
        );
    }

    /// Runs the tool together with the editor history, the way the UI uses it.
    #[test]
    fn the_editor_history_undoes_and_redoes_set_commands() {
        use crate::map_editor::map_editor_history::{
            MapEditorHistoryPlugin, RedoCommand, UndoCommand,
        };
        use bevy::state::app::StatesPlugin;
        use simulation::{HexagonalMap, Id, TileData};

        let mut app = App::new();
        app.add_plugins(StatesPlugin);
        app.insert_state(AppState::MapEditor);
        app.init_state::<MapState>();
        app.add_sub_state::<MapEditorTool>();
        app.add_message::<crate::map_editor::UseToolCommand>();
        // The history writes every tool's messages.
        app.add_message::<super::super::raise_tiles::RaiseTiles>();
        app.add_message::<super::super::lower_tiles::LowerTiles>();
        app.add_message::<super::super::paint_tiles::PaintTiles>();
        app.add_message::<super::super::set_fluid::SetFluid>();
        app.add_plugins((MapEditorHistoryPlugin, SpawnPositionsPlugin));
        app.insert_resource(GameMap {
            radius: 1,
            tiles: HexagonalMap::new(Hex::ZERO, 1, |_| TileData {
                height: 1,
                surface: Id::from_name("Grass"),
                fluid: None,
            }),
            spawn_positions: vec![set(&[A], &[])],
        });
        app.update();

        let state = |app: &App| {
            State::new(
                app.world().resource::<GameMap>().spawn_positions.clone(),
                app.world()
                    .resource::<SpawnPositionsToolData>()
                    .selected_set,
            )
        };
        let send = |app: &mut App, f: &dyn Fn(&mut World)| {
            f(app.world_mut());
            // Messages may be applied a frame after they were written.
            app.update();
            app.update();
        };

        let before = State::new(vec![set(&[A], &[])], 0);
        let added = State::new(vec![set(&[A], &[]), set(&[], &[])], 1);

        send(&mut app, &|world| {
            world.write_message(SpawnSetCommand::Add);
        });
        assert_eq!(added, state(&app));

        send(&mut app, &|world| {
            world.write_message(UndoCommand);
        });
        assert_eq!(before, state(&app));

        send(&mut app, &|world| {
            world.write_message(RedoCommand);
        });
        assert_eq!(added, state(&app));
    }

    #[test]
    fn undoing_a_sequence_restores_each_step() {
        let mut history = Vec::new();
        let mut states = Vec::new();
        let mut state = State::new(vec![set(&[], &[])], 0);

        let steps: [&dyn Fn(&State) -> SpawnPositionsChange; 5] = [
            &|s| s.toggle(&[A], SpawnSide::Player),
            &|s| s.set_command(SpawnSetCommand::Add),
            &|s| s.toggle(&[A], SpawnSide::Enemy),
            &|s| s.set_command(SpawnSetCommand::Select(0)),
            &|s| s.toggle(&[A], SpawnSide::Enemy),
        ];
        for step in steps {
            states.push(state.clone());
            let change = step(&state);
            state.apply(&change);
            history.push(change.reverse());
        }

        assert_eq!(State::new(vec![set(&[], &[A]), set(&[], &[A])], 0), state);

        while let Some(undo) = history.pop() {
            state.apply(&undo);
            assert_eq!(states.pop().unwrap(), state);
        }
    }
}
