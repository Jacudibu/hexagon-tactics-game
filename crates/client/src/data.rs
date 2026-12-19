//! Loads the data files from disk.
//!
//! What things do is handed to the rules as [simulation::Definitions].
//! How things look, such as materials, stays here.

use bevy::app::App;
use bevy::prelude::{AppExtStates, Plugin};
use leafwing_manifest::plugin::{ManifestPlugin, RegisterManifest};

mod fluid;
mod manifests;
mod tile_surface;
mod unit_race;

use leafwing_manifest::asset_state::SimpleAssetState;

pub use fluid::{FluidDataManifest, FluidLook};
pub use manifests::AllDataManifests;
pub use tile_surface::{TileSurfaceDataManifest, TileSurfaceLook};
pub use unit_race::UnitRaceManifest;

pub struct DataPlugin;
impl Plugin for DataPlugin {
    fn build(&self, app: &mut App) {
        app.init_state::<SimpleAssetState>();
        app.add_plugins(ManifestPlugin::<SimpleAssetState>::default());
        app.register_manifest::<UnitRaceManifest>("data/races.ron");
        app.register_manifest::<TileSurfaceDataManifest>("data/tile_surfaces.ron");
        app.register_manifest::<FluidDataManifest>("data/fluids.ron");
    }
}

#[cfg(test)]
mod tests {
    use super::DataPlugin;
    use bevy::log::LogPlugin;
    use bevy::prelude::*;
    use bevy::state::app::StatesPlugin;

    #[test]
    fn plugin_smoke_test() {
        let mut app = App::default();
        app.add_plugins((
            MinimalPlugins,
            AssetPlugin::default(),
            LogPlugin::default(),
            StatesPlugin,
        ));
        app.add_plugins(DataPlugin);

        app.update();
    }
}
