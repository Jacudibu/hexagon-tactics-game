use crate::map;
use crate::map::TileChangeRequest;
use crate::map_editor::map_editor_history::{
    HistoryAction, HistoryActionTrait, TrackHistoryAction,
};
use crate::map_editor::map_editor_tool::{MapEditorTool, SelectedTiles, register_tool};
use bevy::prelude::*;
use simulation::{Fluid, FluidData, GameMap, Hex, Id, TileData};

#[derive(Message, Clone)]
pub struct SetFluid {
    pub positions: Vec<Hex>,
    /// The fluid on each tile before the change, `None` for a dry tile.
    pub before: Vec<Option<Fluid>>,
    /// The fluid on each tile after the change, `None` for a dry tile.
    pub after: Vec<Option<Fluid>>,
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

        let fluid_height = tile_data.fluid.as_ref().map_or(0, |fluid| fluid.height);

        let Some(new_fluid_height) =
            next_fluid_height(tile_data.height, fluid_height, tool_data.direction)
        else {
            continue;
        };

        before.push(tile_data.fluid.clone());
        after.push(fluid_with_height(new_fluid_height, fluid_id));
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

/// A fluid of the given `kind` and `height`, or `None` for height 0.
#[must_use]
fn fluid_with_height(height: u8, kind: Id<FluidData>) -> Option<Fluid> {
    match height {
        0 => None,
        height => Some(Fluid { height, kind }),
    }
}

/// The fluid height after raising (positive `direction`) or lowering it,
/// or `None` if the fluid on this tile can't change in that direction.
#[must_use]
fn next_fluid_height(tile_height: u8, fluid_height: u8, direction: i8) -> Option<u8> {
    if direction > 0 {
        if fluid_height >= map::MAX_FLUID_HEIGHT || fluid_height + tile_height >= map::MAX_HEIGHT {
            return None;
        }
    } else if fluid_height == 0 {
        return None;
    }

    Some(fluid_height.saturating_add_signed(direction))
}

fn apply_set_fluid(
    mut messages: MessageReader<SetFluid>,
    mut change_requests: MessageWriter<TileChangeRequest>,
    map: Res<GameMap>,
) {
    for message in messages.read() {
        for (pos, new_fluid) in message.positions.iter().zip(&message.after) {
            let Some(tile) = map.get_tile(*pos) else {
                error!("Unable to get tile at {pos:?}");
                return;
            };

            change_requests.write(TileChangeRequest {
                hex: *pos,
                new_data: TileData {
                    height: tile.height,
                    surface: tile.surface,
                    fluid: new_fluid.clone(),
                },
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{fluid_with_height, next_fluid_height};
    use crate::map;
    use simulation::{FluidData, Id};

    const WATER: Id<FluidData> = Id::from_name("Water");

    #[test]
    fn fluid_with_height_0_is_none() {
        assert!(fluid_with_height(0, WATER).is_none());
    }

    #[test]
    fn fluid_with_height_keeps_height_and_kind() {
        let fluid = fluid_with_height(1, WATER).expect("fluid should exist");
        assert_eq!(1, fluid.height);
        assert_eq!(WATER, fluid.kind);
    }

    #[test]
    fn raising_adds_fluid_to_a_dry_tile() {
        assert_eq!(Some(1), next_fluid_height(5, 0, 1));
    }

    #[test]
    fn raising_stops_at_max_fluid_height() {
        assert_eq!(None, next_fluid_height(5, map::MAX_FLUID_HEIGHT, 1));
    }

    #[test]
    fn raising_a_fluid_deeper_than_allowed_fails() {
        assert_eq!(None, next_fluid_height(5, map::MAX_FLUID_HEIGHT + 1, 1));
    }

    #[test]
    fn raising_stops_at_max_height() {
        assert_eq!(None, next_fluid_height(map::MAX_HEIGHT, 0, 1));
    }

    #[test]
    fn lowering_removes_fluid() {
        assert_eq!(Some(0), next_fluid_height(5, 1, -1));
    }

    #[test]
    fn lowering_a_dry_tile_fails() {
        assert_eq!(None, next_fluid_height(5, 0, -1));
    }

    #[test]
    fn lowering_works_on_fluids_deeper_than_allowed() {
        assert_eq!(
            Some(map::MAX_FLUID_HEIGHT),
            next_fluid_height(5, map::MAX_FLUID_HEIGHT + 1, -1)
        );
    }
}
