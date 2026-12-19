use bevy::app::{App, Plugin};
use bevy::prelude::Message;
use hexx::Hex;
use types::TileData;

pub struct ProtocolPlugin;
impl Plugin for ProtocolPlugin {
    fn build(&self, app: &mut App) {
        app.add_message::<TileChangedEvent>();
        app.add_message::<TileChangeRequest>();
    }
}

/// Client->Server Event used to request changes to the [GameMap].
#[derive(Message)]
pub struct TileChangeRequest {
    pub hex: Hex,
    pub new_data: TileData,
}

/// Server->Client Event emitted when a tile on the [GameMap] has changed.
#[derive(Message)]
pub struct TileChangedEvent {
    pub hex: Hex,
    pub old_data: TileData,
    pub new_data: TileData,
}
