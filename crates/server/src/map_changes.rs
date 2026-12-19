use bevy::app::{App, Plugin, Update};
use bevy::log::error;
use bevy::prelude::{MessageWriter, PopulatedMessageReader, ResMut};
use hexx::storage::HexStore;
use protocol::{TileChangeRequest, TileChangedEvent};
use types::GameMap;

/// Listens to [TileChangeRequest]s in order to push those changes into the existing tile entities.
pub struct MapChangeTilePlugin;
impl Plugin for MapChangeTilePlugin {
    fn build(&self, app: &mut App) {
        app.add_message::<TileChangedEvent>();
        app.add_message::<TileChangeRequest>();
        app.add_systems(
            Update,
            change_request_listener, //.run_if(in_state(MapState::Ready)),
        );
    }
}
fn change_request_listener(
    mut change_requests: PopulatedMessageReader<TileChangeRequest>,
    mut change_events: MessageWriter<TileChangedEvent>,
    mut map: ResMut<GameMap>,
) {
    for request in change_requests.read() {
        let Some(tile) = map.tiles.get_mut(request.hex) else {
            error!(
                "Failed to execute map change request. Tile {:?} does not exist!",
                request.hex
            );
            continue;
        };

        let old_data = tile.clone();
        let new_data = request.new_data.clone();

        // TODO: Send individual change events?
        tile.height = request.new_data.height;
        tile.surface = request.new_data.surface;
        tile.fluid = request.new_data.fluid.clone();

        change_events.write(TileChangedEvent {
            hex: request.hex,
            old_data,
            new_data,
        });
    }
}
