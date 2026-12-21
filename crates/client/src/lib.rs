mod battle;
mod camera;
mod data;
mod load;
mod main_menu;
mod map;
mod map_editor;
mod sprite_material;
mod sprite_picking;
mod squad_selection;
mod tile_material;
mod ui;
mod unit_description;

use crate::battle::BattlePlugin;
use crate::camera::CameraPlugin;
use crate::data::DataPlugin;
use crate::load::LoadPlugin;
use crate::main_menu::MainMenuPlugin;
use crate::map::MapPlugin;
use crate::map_editor::MapEditorPlugin;
use crate::sprite_material::SpriteMaterialPlugin;
use crate::sprite_picking::SpriteAlphaPickingPlugin;
use crate::squad_selection::SquadSelectionPlugin;
use crate::tile_material::TileMaterialPlugin;
use crate::ui::GuiSettingsPlugin;
use bevy::prelude::*;

pub fn create_client_app() -> App {
    let mut app = App::new();
    app.add_plugins(DefaultPlugins)
        .add_plugins(TileMaterialPlugin)
        .add_plugins(SpriteMaterialPlugin)
        .add_plugins(SpriteAlphaPickingPlugin)
        .add_plugins(DataPlugin)
        .add_plugins(LoadPlugin)
        .add_plugins(GuiSettingsPlugin)
        .add_plugins(CameraPlugin)
        .add_plugins(MainMenuPlugin)
        .add_plugins(MapPlugin)
        .add_plugins(MapEditorPlugin)
        .add_plugins(SquadSelectionPlugin)
        .add_plugins(BattlePlugin)
        .insert_state(AppState::MainMenu);

    app
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Default, States)]
pub enum AppState {
    #[default]
    MainMenu,
    MapEditor,
    /// Picking the squad at the start of a run.
    SquadSelection,
    /// A battle, starting with placing the squad.
    Battle,
}
