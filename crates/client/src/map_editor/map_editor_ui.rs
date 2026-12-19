use crate::AppState;
use crate::data::{FluidDataManifest, TileSurfaceDataManifest};
use crate::map::{LoadMapCommand, UnloadMapCommand};
use crate::map_editor::map_editor_history::{RedoCommand, UndoCommand};
use crate::map_editor::map_editor_tool::MapEditorTool;
use crate::map_editor::map_editor_tool::paint_tiles::PaintTilesToolData;
use crate::map_editor::map_editor_tool::set_fluid::SetFluidToolData;
use bevy::feathers::controls::{ButtonVariant, FeathersButton};
use bevy::feathers::theme::ThemedText;
use bevy::prelude::*;
use bevy::state::state::FreelyMutableState;
use bevy::ui_widgets::Activate;
use simulation::{FluidData, GameMap, Id, TileSurfaceData};
use std::env::current_dir;

pub struct MapEditorUiPlugin;
impl Plugin for MapEditorUiPlugin {
    fn build(&self, app: &mut App) {
        app.add_message::<OnSurfaceChanged>();
        app.add_message::<OnFluidChanged>();

        app.add_systems(
            OnEnter(AppState::MapEditor),
            (
                action_buttons.spawn(),
                spawn_save_and_load_button.spawn(),
                spawn_exit_button.spawn(),
                update_toolbar_buttons,
            )
                .chain(),
        );
        app.add_systems(
            OnEnter(MapEditorTool::PaintTiles),
            (spawn_surface_buttons, update_surface_buttons).chain(),
        );
        app.add_systems(
            Update,
            update_surface_buttons.run_if(on_message::<OnSurfaceChanged>),
        );

        app.add_systems(
            OnEnter(MapEditorTool::SetFluid),
            (spawn_fluid_buttons, update_fluid_buttons).chain(),
        );
        app.add_systems(
            Update,
            update_fluid_buttons.run_if(on_message::<OnFluidChanged>),
        );
        app.add_systems(
            Update,
            update_toolbar_buttons.run_if(state_changed::<MapEditorTool>),
        );
    }
}

#[derive(Component, Clone, Default)]
struct MapEditorButtonParent;

#[derive(Component, Clone, Default)]
struct MapEditorToolButton(MapEditorTool);

#[derive(Component, Clone, Default)]
struct TileSurfaceToolButton(u64);

#[derive(Component, Clone, Default)]
struct FluidKindToolButton(u64);

#[derive(Component, Clone, Default)]
struct FluidHeightToolButton(i8);

#[derive(Message)]
struct OnSurfaceChanged;

#[derive(Message)]
struct OnFluidChanged;

pub fn action_buttons() -> impl SceneList {
    bsn! {
        MapEditorButtonParent
        DespawnOnExit<AppState>(AppState::MapEditor)
        Node {
            display: Display::Flex,
            flex_direction: FlexDirection::Column,
            align_items: AlignItems::Stretch,
            justify_content: JustifyContent::Stretch,
            align_self: AlignSelf::Center,
            justify_self: JustifySelf::Start,
            padding: px(8),
            row_gap: px(8),
            min_width: px(80),
        }
        Children [
            @state_change_button("Raise Tiles", MapEditorTool::RaiseTiles) MapEditorToolButton(MapEditorTool::RaiseTiles)
            --
            @state_change_button("Lower Tiles", MapEditorTool::LowerTiles) MapEditorToolButton(MapEditorTool::LowerTiles)
            --
            @state_change_button("Paint Tiles", MapEditorTool::PaintTiles) MapEditorToolButton(MapEditorTool::PaintTiles)
            --
            @state_change_button("Set Fluid", MapEditorTool::SetFluid) MapEditorToolButton(MapEditorTool::SetFluid)
            --
            @message_sender_button("Undo", UndoCommand)
            --
            @message_sender_button("Redo", RedoCommand)
        ]
    }
}

fn spawn_surface_buttons(
    mut commands: Commands,
    parent: Single<Entity, With<MapEditorButtonParent>>,
    surface_data: Res<TileSurfaceDataManifest>,
) {
    let parent = commands
        .spawn_scene(surface_buttons_parent(parent.entity()))
        .id();

    for (id, data) in surface_data.definitions.iter() {
        let child = commands
            .spawn_scene(single_surface_button(id, &data.name))
            .id();
        commands.entity(parent).add_child(child);
    }
}

fn surface_buttons_parent(parent: Entity) -> impl Scene {
    bsn! {
        ChildOf(parent)
        DespawnOnExit<MapEditorTool>(MapEditorTool::PaintTiles)
        Node {
            display: Display::Flex,
            flex_direction: FlexDirection::Column,
            align_items: AlignItems::Stretch,
            justify_content: JustifyContent::Stretch,
            align_self: AlignSelf::Center,
            justify_self: JustifySelf::Start,
            padding: px(8),
            row_gap: px(8),
            min_width: px(80),
        }
    }
}

fn spawn_fluid_buttons(
    mut commands: Commands,
    parent: Single<Entity, With<MapEditorButtonParent>>,
    fluid_data: Res<FluidDataManifest>,
) {
    let parent = commands
        .spawn_scene(fluid_buttons_parent(parent.entity()))
        .id();
    for (id, data) in fluid_data.definitions.iter() {
        let child = commands
            .spawn_scene(single_fluid_kind_button(id, &data.name))
            .id();
        commands.entity(parent).add_child(child);
    }
}

fn fluid_buttons_parent(parent: Entity) -> impl Scene {
    bsn! {
        ChildOf(parent)
        DespawnOnExit<MapEditorTool>(MapEditorTool::SetFluid)
        Node {
            display: Display::Flex,
            flex_direction: FlexDirection::Column,
            align_items: AlignItems::Stretch,
            justify_content: JustifyContent::Stretch,
            align_self: AlignSelf::Center,
            justify_self: JustifySelf::Start,
            padding: px(8),
            row_gap: px(8),
            min_width: px(80),
        }
        Children [
            @single_fluid_height_button(1, "+1")
            --
            @single_fluid_height_button(-1, "-1")
        ]
    }
}

fn single_fluid_height_button(strength: i8, text: &str) -> impl Scene {
    bsn! {
        @button(text)
        on (move |_activate: On<Activate>, mut tool_data: ResMut<SetFluidToolData>, mut fluid_changed: MessageWriter<OnFluidChanged>| {
            tool_data.direction = strength;
            fluid_changed.write(OnFluidChanged);
        })
        FluidHeightToolButton(strength)
    }
}

fn single_fluid_kind_button(fluid: Id<FluidData>, text: &str) -> impl Scene {
    let raw_fluid_id = fluid.raw();

    bsn! {
        @button(text)
        on (move |_activate: On<Activate>, mut tool_data: ResMut<SetFluidToolData>, mut fluid_changed: MessageWriter<OnFluidChanged>| {
            tool_data.fluid = Some(fluid);
            fluid_changed.write(OnFluidChanged);
        })
        FluidKindToolButton(raw_fluid_id)
    }
}

fn button(text: &str) -> impl Scene {
    bsn! {
        @FeathersButton {
            @caption: bsn! { Text(text) ThemedText },
        }
        AccessibleLabel(text)
    }
}

fn single_surface_button(surface: Id<TileSurfaceData>, text: &str) -> impl Scene {
    let raw_surface_id = surface.raw();

    bsn! {
        @button(text)
        on (move |_activate: On<Activate>, mut tool_data: ResMut<PaintTilesToolData>, mut surface_changed: MessageWriter<OnSurfaceChanged>| {
            tool_data.surface = Some(surface);
            surface_changed.write(OnSurfaceChanged);
        })
        TileSurfaceToolButton(raw_surface_id)
    }
}

pub fn state_change_button<T>(text: &str, tool: T) -> impl Scene
where
    T: FreelyMutableState + Copy,
{
    bsn! {
        @button(text)
        on (move |_activate: On<Activate>, mut next_state: ResMut<NextState<T>>| {
            next_state.set(tool);
        }
    )}
}

pub fn message_sender_button<T>(text: &str, message: T) -> impl Scene
where
    T: Message + Copy,
{
    bsn! {
        @button(text)
        on (move |_activate: On<Activate>, mut message_writer: MessageWriter<T>| {
            message_writer.write(message);
        }
    )}
}

fn update_toolbar_buttons(
    tool_data: Res<State<MapEditorTool>>,
    mut buttons: Query<(&MapEditorToolButton, &mut ButtonVariant)>,
) {
    for (button, mut variant) in &mut buttons {
        *variant = if button.0 == *tool_data.get() {
            ButtonVariant::Primary
        } else {
            ButtonVariant::Normal
        };
    }
}

fn update_surface_buttons(
    tool_data: Res<PaintTilesToolData>,
    mut buttons: Query<(&TileSurfaceToolButton, &mut ButtonVariant)>,
) {
    let Some(surface) = tool_data.surface else {
        return;
    };

    for (button, mut variant) in &mut buttons {
        *variant = if button.0 == surface.raw() {
            ButtonVariant::Primary
        } else {
            ButtonVariant::Normal
        };
    }
}

fn update_fluid_buttons(
    tool_data: Res<SetFluidToolData>,
    mut fluid_kind_buttons: Query<
        (&FluidKindToolButton, &mut ButtonVariant),
        Without<FluidHeightToolButton>,
    >,
    mut fluid_height_buttons: Query<
        (&FluidHeightToolButton, &mut ButtonVariant),
        Without<FluidKindToolButton>,
    >,
) {
    let Some(fluid) = tool_data.fluid else {
        return;
    };

    for (button, mut variant) in &mut fluid_kind_buttons {
        *variant = if button.0 == fluid.raw() {
            ButtonVariant::Primary
        } else {
            ButtonVariant::Normal
        };
    }

    for (button, mut variant) in &mut fluid_height_buttons {
        *variant = if button.0 == tool_data.direction {
            ButtonVariant::Primary
        } else {
            ButtonVariant::Normal
        };
    }
}

fn spawn_save_and_load_button() -> impl SceneList {
    bsn_list! {
        @save_button()
    }
}

fn save_button() -> impl Scene {
    bsn! {
        DespawnOnExit<AppState>(AppState::MapEditor)
        Node {
            display: Display::Flex,
            flex_direction: FlexDirection::Column,
            align_items: AlignItems::Stretch,
            justify_content: JustifyContent::Stretch,
            align_self: AlignSelf::End,
            justify_self: JustifySelf::Start,
            padding: px(8),
            row_gap: px(8),
            min_width: px(80),
        }
        Children [
            @button("Save")
            on (move |_activate: On<Activate>, map: Res<GameMap>| -> Result<(), BevyError> {
                let dir = current_dir()?
                    .join("assets")
                    .join("maps");

                let _ = persistence::write_map(&map, &dir.join("test.map.ron"));

                Ok(())
            })
            --
            @button("Load")
            on (move |_activate: On<Activate>, mut message_writer: MessageWriter<LoadMapCommand>| -> Result<(), BevyError> {
                let dir = current_dir()?
                    .join("assets")
                    .join("maps")
                    .join("test.map.ron");

                message_writer.write(LoadMapCommand::Path {path: dir});

                Ok(())
            })
        ]
    }
}

fn spawn_exit_button() -> impl SceneList {
    bsn_list! {@exit_button()}
}

fn exit_button() -> impl Scene {
    bsn! {
        DespawnOnExit<AppState>(AppState::MapEditor)
        Node {
            display: Display::Flex,
            flex_direction: FlexDirection::Column,
            align_items: AlignItems::Stretch,
            justify_content: JustifyContent::Stretch,
            align_self: AlignSelf::End,
            justify_self: JustifySelf::End,
            padding: px(8),
            row_gap: px(8),
            min_width: px(80),
        }
        Children [
            @button("Exit")
            on (move | _activate: On<Activate>, mut unload_map_commands: MessageWriter<UnloadMapCommand>|
                    -> Result<(), BevyError> {

                unload_map_commands.write(UnloadMapCommand::UnloadAndReturnToMainMenu);

                Ok(())
            })
        ]
    }
}
