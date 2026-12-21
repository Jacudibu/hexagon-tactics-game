use crate::AppState;
use crate::squad_selection::StartRunCommand;
use bevy::feathers::controls::{ButtonVariant, FeathersButton};
use bevy::feathers::theme::ThemedText;
use bevy::input_focus::{AutoFocus, InputFocus};
use bevy::prelude::*;
use bevy::ui_widgets::Activate;

pub struct MainMenuPlugin;
impl Plugin for MainMenuPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<InputFocus>()
            .add_systems(OnEnter(AppState::MainMenu), menu.spawn())
            .add_systems(Last, app_exit_listener.run_if(on_message::<AppExit>));
    }
}

fn menu() -> impl SceneList {
    bsn! {
        DespawnOnExit<AppState>(AppState::MainMenu)
        Node {
            display: Display::Flex,
            flex_direction: FlexDirection::Column,
            align_items: AlignItems::Stretch,
            justify_content: JustifyContent::Stretch,
            align_self: AlignSelf::Center,
            justify_self: JustifySelf::Center,
            padding: px(8),
            row_gap: px(8),
            width: percent(30),
            min_width: px(200),
        }
        Children [
            @FeathersButton {
                @caption: bsn! { Text("Play") ThemedText },
                @variant: ButtonVariant::Primary,
            }
            AccessibleLabel("Play")
            on (|_activate: On<Activate>, mut writer: MessageWriter<StartRunCommand>| {
                writer.write(StartRunCommand);
            })
            AutoFocus
            --
            @FeathersButton {
                @caption: bsn! { Text("Editor") ThemedText },
            }
            AccessibleLabel("Editor")
            on (|_activate: On<Activate>, mut state: ResMut<NextState<AppState>>| {
                state.set(AppState::MapEditor);
            })
            --
            @FeathersButton {
                @caption: bsn! { Text("Exit") ThemedText },
            }
            AccessibleLabel("Exit")
            on (|_activate: On<Activate>, mut writer: MessageWriter<AppExit>| {
                writer.write(AppExit::Success);
            })
        ]
    }
}

fn app_exit_listener() {
    info!("AppExit received!");
}
