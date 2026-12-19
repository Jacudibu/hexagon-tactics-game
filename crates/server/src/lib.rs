mod map_changes;

use bevy::app::App;
use bevy::prelude::Plugin;
use protocol::ProtocolPlugin;

pub struct ServerPlugin;
impl Plugin for ServerPlugin {
    fn build(&self, app: &mut App) {
        if !app.is_plugin_added::<ProtocolPlugin>() {
            app.add_plugins(ProtocolPlugin);
        }
        app.add_plugins(map_changes::MapChangeTilePlugin);
    }
}
