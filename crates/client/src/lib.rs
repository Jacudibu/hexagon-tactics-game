mod camera;
mod load;
mod main_menu;
mod map;
mod map_editor;
mod ui;

use crate::camera::CameraPlugin;
use crate::load::LoadPlugin;
use crate::main_menu::MainMenuPlugin;
use crate::map::MapPlugin;
use crate::map_editor::MapEditorPlugin;
use crate::ui::GuiSettingsPlugin;
use bevy::prelude::*;
use data::DataPlugin;
use protocol::ProtocolPlugin;

pub fn create_client_app() -> App {
    let mut app = App::new();
    app.add_plugins(DefaultPlugins)
        .add_plugins(DataPlugin)
        .add_plugins(ProtocolPlugin)
        .add_plugins(LoadPlugin)
        .add_plugins(GuiSettingsPlugin)
        .add_plugins(CameraPlugin)
        .add_plugins(MainMenuPlugin)
        .add_plugins(MapPlugin)
        .add_plugins(MapEditorPlugin)
        .insert_state(AppState::MainMenu);

    app
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Default, States)]
pub enum AppState {
    #[default]
    MainMenu,
    MapEditor,
}
