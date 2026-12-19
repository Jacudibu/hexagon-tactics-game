use crate::map;
use crate::map::TileChangeRequest;
use crate::map_editor::map_editor_history::{
    HistoryAction, HistoryActionTrait, TrackHistoryAction,
};
use crate::map_editor::map_editor_tool::{MapEditorTool, SelectedTiles, register_tool};
use bevy::prelude::*;
use data::{FluidData, Id};
use types::{Fluid, GameMap, Hex, TileData};

#[derive(Message, Clone)]
pub struct SetFluid {
    pub positions: Vec<Hex>,
    pub before: Vec<(u8, Id<FluidData>)>,
    pub after: Vec<(u8, Id<FluidData>)>,
}

#[derive(Resource)]
pub struct SetFluidToolData {
    pub direction: i8,
    pub fluid: Option<Id<FluidData>>,
}

impl Default for SetFluidToolData {
    fn default() -> Self {
        Self {
            direction: 1,
            fluid: None,
        }
    }
}

impl HistoryActionTrait<SetFluid, SetFluid> for SetFluid {
    fn reverse(self) -> SetFluid {
        SetFluid {
            positions: self.positions,
            before: self.after,
            after: self.before,
        }
    }
}

pub struct SetFluidPlugin;
impl Plugin for SetFluidPlugin {
    fn build(&self, app: &mut App) {
        register_tool!(
            app,
            SetFluid,
            SetFluidToolData,
            MapEditorTool::SetFluid,
            set_fluid,
            apply_set_fluid
        );
    }
}

fn set_fluid(
    mut writer: MessageWriter<SetFluid>,
    selected_tiles: Res<SelectedTiles>,
    map: Res<GameMap>,
    mut history_writer: MessageWriter<TrackHistoryAction>,
    tool_data: Res<SetFluidToolData>,
) {
    let Some(fluid_id) = tool_data.fluid else {
        return;
    };

    let mut positions = Vec::new();
    let mut before = Vec::new();
    let mut after = Vec::new();

    for hex in selected_tiles.tiles.iter() {
        let tile_data = map.get_tile_unchecked(*hex);

        let (fluid_height, fluid_kind) = match &tile_data.fluid {
            None => (0, fluid_id), // kind doesn't matter, option feels overkill
            Some(fluid) => (fluid.height, fluid_id),
        };

        if tool_data.direction > 0 {
            if fluid_height + tile_data.height >= map::MAX_HEIGHT {
                continue;
            }
        } else {
            if fluid_height == 0 {
                continue;
            }
        }

        before.push((fluid_height, fluid_kind));
        after.push((
            fluid_height.saturating_add_signed(tool_data.direction),
            fluid_id,
        ));
        positions.push(*hex);
    }

    if positions.is_empty() {
        return;
    }

    let action = SetFluid {
        positions,
        before,
        after,
    };
    writer.write(action.clone());

    history_writer.write(TrackHistoryAction(
        HistoryAction::SetFluid(action).reverse(),
    ));
}

fn apply_set_fluid(
    mut messages: MessageReader<SetFluid>,
    mut change_requests: MessageWriter<TileChangeRequest>,
    map: Res<GameMap>,
) {
    for message in messages.read() {
        for (pos, (height, kind)) in message.positions.iter().zip(&message.after) {
            let Some(tile) = map.get_tile(*pos) else {
                error!("Unable to get tile at {pos:?}");
                return;
            };

            let new_fluid = match height {
                0 => None,
                x => Some(Fluid {
                    height: *x,
                    kind: *kind,
                }),
            };

            change_requests.write(TileChangeRequest {
                hex: *pos,
                new_data: TileData {
                    height: tile.height,
                    surface: tile.surface,
                    fluid: new_fluid,
                },
            });
        }
    }
}
