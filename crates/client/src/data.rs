//! Loads the data files from disk.
//!
//! What things do is handed to the rules as [simulation::Definitions].
//! Visuals, such as materials, stay here.

use bevy::app::App;
use bevy::prelude::{AppExtStates, Plugin};
use leafwing_manifest::plugin::{ManifestPlugin, RegisterManifest};

mod fluid;
mod manifests;
mod monster;
mod tile_surface;
mod unit_class;
mod unit_race;

use leafwing_manifest::asset_state::SimpleAssetState;

pub use fluid::{FluidDataManifest, FluidVisuals};
pub use manifests::AllDataManifests;
pub use monster::MonsterManifest;
pub use tile_surface::{TileSurfaceDataManifest, TileSurfaceVisuals};
pub use unit_class::UnitClassManifest;
pub use unit_race::UnitRaceManifest;

pub struct DataPlugin;
impl Plugin for DataPlugin {
    fn build(&self, app: &mut App) {
        app.init_state::<SimpleAssetState>();
        app.add_plugins(ManifestPlugin::<SimpleAssetState>::default());
        app.register_manifest::<UnitClassManifest>("data/classes.ron");
        app.register_manifest::<UnitRaceManifest>("data/races.ron");
        app.register_manifest::<MonsterManifest>("data/monsters.ron");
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

    fn read_data_file(file_name: &str) -> String {
        let path = format!(
            "{}/../../assets/data/{file_name}",
            env!("CARGO_MANIFEST_DIR")
        );
        std::fs::read_to_string(&path).unwrap_or_else(|error| panic!("{path}: {error}"))
    }

    #[test]
    fn classes_file_parses() {
        ron::from_str::<super::unit_class::RawUnitClassManifest>(&read_data_file("classes.ron"))
            .unwrap();
    }

    #[test]
    fn races_file_parses() {
        ron::from_str::<super::unit_race::RawUnitRaceManifest>(&read_data_file("races.ron"))
            .unwrap();
    }

    #[test]
    fn monsters_file_parses() {
        ron::from_str::<super::monster::RawMonsterManifest>(&read_data_file("monsters.ron"))
            .unwrap();
    }
}
