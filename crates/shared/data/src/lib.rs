use bevy::app::App;
use bevy::prelude::{AppExtStates, Plugin};
use leafwing_manifest::plugin::{ManifestPlugin, RegisterManifest};

mod manifests;
pub mod required_constants;
mod unit_race;

pub use leafwing_manifest::asset_state::SimpleAssetState;
pub use leafwing_manifest::identifier::Id;
pub use manifests::AllDataManifests;
pub use manifests::fluid::{FluidData, FluidDataManifest};
pub use manifests::tile_surface::{TileSurfaceData, TileSurfaceDataManifest};
pub use unit_race::{UnitRace, UnitRaceManifest};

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
    use crate::DataPlugin;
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
