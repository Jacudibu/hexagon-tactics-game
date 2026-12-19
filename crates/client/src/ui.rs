use bevy::app::{App, Plugin};
use bevy::feathers::FeathersPlugins;
use bevy::feathers::dark_theme::create_dark_theme;
use bevy::feathers::theme::UiTheme;

/// Initializes the GUI theme.
pub struct GuiSettingsPlugin;
impl Plugin for GuiSettingsPlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins(FeathersPlugins)
            .insert_resource(UiTheme(create_dark_theme()));
    }
}
