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

        let (fluid_height, fluid_kind) = current_fluid(tile_data, fluid_id);

        let Some(new_fluid_height) =
            next_fluid_height(tile_data.height, fluid_height, tool_data.direction)
        else {
            continue;
        };

        before.push((fluid_height, fluid_kind));
        after.push((new_fluid_height, fluid_id));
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

/// The height and kind of the fluid on `tile`, used to restore it on undo.
///
/// A dry tile has height 0 and reports `fallback` as its kind, which is never applied.
#[must_use]
fn current_fluid(tile: &TileData, fallback: Id<FluidData>) -> (u8, Id<FluidData>) {
    match &tile.fluid {
        None => (0, fallback),
        Some(fluid) => (fluid.height, fluid.kind),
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

#[cfg(test)]
mod tests {
    use super::{current_fluid, next_fluid_height};
    use crate::map;
    use simulation::{Fluid, FluidData, Id, TileData, TileSurfaceData};

    const GRASS: Id<TileSurfaceData> = Id::from_name("Grass");
    const WATER: Id<FluidData> = Id::from_name("Water");
    const LAVA: Id<FluidData> = Id::from_name("Lava");

    #[test]
    fn current_fluid_keeps_the_existing_kind() {
        let tile = TileData {
            height: 5,
            surface: GRASS,
            fluid: Some(Fluid {
                height: 1,
                kind: WATER,
            }),
        };

        // Selecting lava must not change what undo restores.
        assert_eq!((1, WATER), current_fluid(&tile, LAVA));
    }

    #[test]
    fn current_fluid_of_a_dry_tile_has_height_0() {
        let tile = TileData {
            height: 5,
            surface: GRASS,
            fluid: None,
        };

        assert_eq!(0, current_fluid(&tile, LAVA).0);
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
