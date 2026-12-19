use crate::AppState;
use crate::data::{FluidDataManifest, TileSurfaceDataManifest};
use crate::map::{LoadMapCommand, UnloadMapCommand};
use crate::map_editor::map_editor_history::{RedoCommand, UndoCommand};
use crate::map_editor::map_editor_tool::MapEditorTool;
use crate::map_editor::map_editor_tool::paint_tiles::PaintTilesToolData;
use crate::map_editor::map_editor_tool::set_fluid::SetFluidToolData;
use crate::map_editor::map_editor_tool::spawn_positions::{
    SpawnPositionsToolData, SpawnSetCommand,
};
use bevy::feathers::controls::{ButtonVariant, FeathersButton};
use bevy::feathers::theme::ThemedText;
use bevy::prelude::*;
use bevy::state::state::FreelyMutableState;
use bevy::ui::InteractionDisabled;
use bevy::ui_widgets::Activate;
use simulation::{FluidData, GameMap, Id, SpawnSide, TileSurfaceData};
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

        app.add_systems(
            OnEnter(MapEditorTool::SpawnPositions),
            spawn_spawn_position_buttons,
        );
        app.add_systems(
            Update,
            (rebuild_spawn_set_buttons, update_spawn_position_buttons)
                .chain()
                .run_if(in_state(MapEditorTool::SpawnPositions)),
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

/// The row of set buttons of the spawn position tool, rebuilt whenever the number of sets changes.
#[derive(Component, Clone, Default)]
struct SpawnSetButtonRow {
    /// The number of sets the buttons were built for.
    built_for: Option<usize>,
}

#[derive(Component, Clone, Default)]
struct SpawnSetButton(usize);

#[derive(Component, Clone, Default)]
struct RemoveSpawnSetButton;

#[derive(Component, Clone)]
struct SpawnSideButton(SpawnSide);

impl Default for SpawnSideButton {
    fn default() -> Self {
        Self(SpawnSide::Player)
    }
}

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
            @state_change_button("Spawn Positions", MapEditorTool::SpawnPositions) MapEditorToolButton(MapEditorTool::SpawnPositions)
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

fn spawn_spawn_position_buttons(
    mut commands: Commands,
    parent: Single<Entity, With<MapEditorButtonParent>>,
) {
    commands.spawn_scene(spawn_position_buttons_parent(parent.entity()));
}

fn spawn_position_buttons_parent(parent: Entity) -> impl Scene {
    bsn! {
        ChildOf(parent)
        DespawnOnExit<MapEditorTool>(MapEditorTool::SpawnPositions)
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
            SpawnSetButtonRow
            Node {
                display: Display::Flex,
                flex_direction: FlexDirection::Row,
                column_gap: px(8),
            }
            --
            Node {
                display: Display::Flex,
                flex_direction: FlexDirection::Row,
                column_gap: px(8),
            }
            Children [
                @spawn_side_button(SpawnSide::Player, "Player")
                --
                @spawn_side_button(SpawnSide::Enemy, "Enemy")
            ]
        ]
    }
}

fn spawn_side_button(side: SpawnSide, text: &str) -> impl Scene {
    bsn! {
        @button(text)
        on (move |_activate: On<Activate>, mut tool_data: ResMut<SpawnPositionsToolData>| {
            tool_data.side = side;
        })
        SpawnSideButton(side)
    }
}

/// Rebuilds the set buttons (`1`, `2`, …, "Add set", "Remove set") when the number of sets changed.
fn rebuild_spawn_set_buttons(
    mut commands: Commands,
    map: Res<GameMap>,
    mut rows: Query<(Entity, &mut SpawnSetButtonRow)>,
) {
    let set_count = map.spawn_positions.len();
    for (row, mut row_data) in &mut rows {
        if row_data.built_for == Some(set_count) {
            continue;
        }
        row_data.built_for = Some(set_count);

        commands.entity(row).despawn_related::<Children>();
        for index in 0..set_count {
            let text = (index + 1).to_string();
            let child = commands.spawn_scene(spawn_set_button(index, &text)).id();
            commands.entity(row).add_child(child);
        }

        let add = commands
            .spawn_scene(message_sender_button("Add set", SpawnSetCommand::Add))
            .id();
        let remove = commands.spawn_scene(remove_spawn_set_button()).id();
        commands.entity(row).add_children(&[add, remove]);
    }
}

fn spawn_set_button(index: usize, text: &str) -> impl Scene {
    bsn! {
        @message_sender_button(text, SpawnSetCommand::Select(index))
        SpawnSetButton(index)
    }
}

fn remove_spawn_set_button() -> impl Scene {
    bsn! {
        @message_sender_button("Remove set", SpawnSetCommand::Remove)
        RemoveSpawnSetButton
    }
}

fn update_spawn_position_buttons(
    mut commands: Commands,
    map: Res<GameMap>,
    tool_data: Res<SpawnPositionsToolData>,
    mut set_buttons: Query<(&SpawnSetButton, &mut ButtonVariant), Without<SpawnSideButton>>,
    mut side_buttons: Query<(&SpawnSideButton, &mut ButtonVariant), Without<SpawnSetButton>>,
    remove_buttons: Query<(Entity, Has<InteractionDisabled>), With<RemoveSpawnSetButton>>,
) {
    for (button, mut variant) in &mut set_buttons {
        let wanted = if button.0 == tool_data.selected_set {
            ButtonVariant::Primary
        } else {
            ButtonVariant::Normal
        };
        variant.set_if_neq(wanted);
    }

    for (button, mut variant) in &mut side_buttons {
        let wanted = if button.0 == tool_data.side {
            ButtonVariant::Primary
        } else {
            ButtonVariant::Normal
        };
        variant.set_if_neq(wanted);
    }

    // A map keeps at least one set.
    let can_remove = map.spawn_positions.len() > 1;
    for (entity, disabled) in &remove_buttons {
        if can_remove && disabled {
            commands.entity(entity).remove::<InteractionDisabled>();
        } else if !can_remove && !disabled {
            commands.entity(entity).insert(InteractionDisabled);
        }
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
