use crate::map;
use crate::map::{PATH_LINE_COLOR, PATH_LINE_OUTLINE_COLOR};
use bevy::asset::RenderAssetUsages;
use bevy::mesh::{Indices, PrimitiveTopology};
use bevy::prelude::*;
use hexx::{ColumnMeshBuilder, EdgeDirection, FaceOptions, HexLayout, MeshInfo, UVOptions};
use std::collections::HashMap;

pub struct LoadPlugin;
impl Plugin for LoadPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Startup, (load_materials, load_meshes, load_sprites));
    }
}

/// The color of player spawn positions, also marking the units of the player's team.
pub const PLAYER_SPAWN_COLOR: Color = Color::srgb(0.45, 0.65, 1.0);

/// The color of enemy spawn positions, also marking the units of the enemy team.
pub const ENEMY_SPAWN_COLOR: Color = Color::srgb(0.55, 0.0, 0.0);

#[derive(Debug, Resource)]
pub struct HighlightMaterials {
    pub cursor: Handle<StandardMaterial>,
    /// The lightest of the [RangeShade](crate::map::RangeShade)s.
    pub range: Handle<StandardMaterial>,
    pub range_medium: Handle<StandardMaterial>,
    pub range_dark: Handle<StandardMaterial>,
    /// The line showing a path, and its outline, see [PathLine](crate::map::PathLine).
    pub path_line: Handle<StandardMaterial>,
    pub path_line_outline: Handle<StandardMaterial>,
    /// The [AttackShade](crate::map::AttackShade)s, from the lightest to the strongest.
    pub attack_range: Handle<StandardMaterial>,
    pub attack: Handle<StandardMaterial>,
    pub attack_hovered: Handle<StandardMaterial>,
    pub active_unit: Handle<StandardMaterial>,
    pub player_spawn: Handle<StandardMaterial>,
    pub enemy_spawn: Handle<StandardMaterial>,
}

#[derive(Debug, Resource)]
pub struct HexagonMeshes {
    pub flat: Handle<Mesh>,
    pub columns: HashMap<u8, Handle<Mesh>>,
    /// Sides of the fluid column between a tile top and the fluid surface, by fluid height and [FluidSides].
    pub fluid_sides: HashMap<(u8, FluidSides), Handle<Mesh>>,
}

/// Which of the six sides of a fluid column exist, one bit per [EdgeDirection].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct FluidSides(u8);

impl FluidSides {
    pub const NONE: Self = Self(0);
    pub const ALL: Self = Self(0b11_1111);

    #[must_use]
    pub fn with(self, direction: EdgeDirection) -> Self {
        Self(self.0 | (1 << direction.index()))
    }

    #[must_use]
    pub fn contains(self, direction: EdgeDirection) -> bool {
        self.0 & (1 << direction.index()) != 0
    }

    /// Every combination with at least one side.
    pub fn all_combinations() -> impl Iterator<Item = Self> {
        (1..=Self::ALL.0).map(Self)
    }
}

#[derive(Debug, Resource)]
pub struct TestCharacterSprites {
    pub _test: Handle<Image>,
    pub _test_dead: Handle<Image>,
    pub _test_monster: Handle<Image>,
    pub _test_monster_dead: Handle<Image>,
}

pub fn load_meshes(mut commands: Commands, mut meshes: ResMut<Assets<Mesh>>) {
    let flat_mesh = generate_hexagon_flat_mesh(&map::HEX_LAYOUT);
    let flat = meshes.add(flat_mesh);

    let mut columns = HashMap::new();
    for height in 0..=map::MAX_HEIGHT {
        let mesh =
            generate_hexagonal_column_mesh(&map::HEX_LAYOUT, map::calculate_tile_height(height));
        let handle = meshes.add(mesh);
        columns.insert(height, handle);
    }

    let mut fluid_sides = HashMap::new();
    for fluid_height in 1..=map::MAX_FLUID_HEIGHT {
        for sides in FluidSides::all_combinations() {
            let mesh = generate_fluid_side_mesh(
                &map::HEX_LAYOUT,
                map::calculate_fluid_column_height(fluid_height),
                sides,
            );
            fluid_sides.insert((fluid_height, sides), meshes.add(mesh));
        }
    }

    commands.insert_resource(HexagonMeshes {
        flat,
        columns,
        fluid_sides,
    })
}

fn generate_hexagon_flat_mesh(hex_layout: &HexLayout) -> Mesh {
    let mesh_info = hexx::mesh::PlaneMeshBuilder::new(hex_layout).build();
    generate_mesh(mesh_info)
}

fn generate_hexagonal_column_mesh(hex_layout: &HexLayout, height: f32) -> Mesh {
    let mesh_info = ColumnMeshBuilder::new(hex_layout, height)
        .without_bottom_face()
        .without_top_face()
        .center_aligned()
        .with_sides_options(side_face_options(height))
        .build();

    generate_mesh(mesh_info)
}

fn side_face_options(height: f32) -> FaceOptions {
    FaceOptions {
        uv: UVOptions {
            flip: BVec2 { x: true, y: true },
            rect: hexx::Rect {
                min: Vec2::ZERO,
                max: Vec2::new(1.0, height),
            },
            ..Default::default()
        },
        ..Default::default()
    }
}

fn generate_fluid_side_mesh(hex_layout: &HexLayout, height: f32, sides: FluidSides) -> Mesh {
    let mesh_info = ColumnMeshBuilder::new(hex_layout, height)
        .without_bottom_face()
        .without_top_face()
        .center_aligned()
        .with_sides_options_fn(|direction| {
            sides.contains(direction).then(|| side_face_options(height))
        })
        .build();

    generate_mesh(mesh_info)
}

fn generate_mesh(mesh_info: MeshInfo) -> Mesh {
    Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::default(),
    )
    .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, mesh_info.vertices)
    .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, mesh_info.normals)
    .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, mesh_info.uvs)
    .with_inserted_indices(Indices::U16(mesh_info.indices))
}

pub fn load_materials(
    mut commands: Commands,
    mut materials: ResMut<Assets<StandardMaterial>>,
    asset_server: Res<AssetServer>,
) {
    commands.insert_resource(HighlightMaterials {
        cursor: materials.add(StandardMaterial {
            base_color: Color::Srgba(Srgba::new(1.0, 1.0, 1.0, 1.0)),
            base_color_texture: Some(asset_server.load("textures/tile_cursor.png")),
            unlit: true,
            alpha_mode: AlphaMode::Blend,
            ..default()
        }),
        range: materials.add(StandardMaterial {
            base_color: Color::Srgba(Srgba::new(0.75, 1.0, 0.75, 1.0)),
            base_color_texture: Some(asset_server.load("textures/tile_cursor_range.png")),
            unlit: true,
            alpha_mode: AlphaMode::Blend,
            ..default()
        }),
        range_medium: materials.add(StandardMaterial {
            base_color: Color::Srgba(Srgba::new(0.25, 0.65, 0.25, 1.0)),
            base_color_texture: Some(asset_server.load("textures/tile_cursor_range.png")),
            unlit: true,
            alpha_mode: AlphaMode::Blend,
            ..default()
        }),
        range_dark: materials.add(StandardMaterial {
            base_color: Color::Srgba(Srgba::new(0.0, 0.3, 0.0, 1.0)),
            base_color_texture: Some(asset_server.load("textures/tile_cursor_range.png")),
            unlit: true,
            alpha_mode: AlphaMode::Blend,
            ..default()
        }),
        attack_range: materials.add(StandardMaterial {
            base_color: Color::Srgba(Srgba::new(1.0, 0.75, 0.75, 1.0)),
            base_color_texture: Some(asset_server.load("textures/tile_cursor_range.png")),
            unlit: true,
            alpha_mode: AlphaMode::Blend,
            ..default()
        }),
        // Without a texture, so the base color's alpha makes it stand out more than the range.
        attack: materials.add(StandardMaterial {
            base_color: Color::Srgba(Srgba::new(0.9, 0.1, 0.1, 0.5)),
            unlit: true,
            alpha_mode: AlphaMode::Blend,
            ..default()
        }),
        attack_hovered: materials.add(StandardMaterial {
            base_color: Color::Srgba(Srgba::new(1.0, 0.0, 0.0, 0.8)),
            unlit: true,
            alpha_mode: AlphaMode::Blend,
            ..default()
        }),
        active_unit: materials.add(StandardMaterial {
            base_color: Color::Srgba(Srgba::new(0.0, 0.0, 1.0, 1.0)),
            base_color_texture: Some(asset_server.load("textures/tile_cursor_active_unit.png")),
            unlit: true,
            alpha_mode: AlphaMode::Blend,
            ..default()
        }),
        player_spawn: materials.add(StandardMaterial {
            base_color: PLAYER_SPAWN_COLOR,
            base_color_texture: Some(asset_server.load("textures/tile_cursor_range.png")),
            unlit: true,
            alpha_mode: AlphaMode::Blend,
            ..default()
        }),
        enemy_spawn: materials.add(StandardMaterial {
            base_color: ENEMY_SPAWN_COLOR,
            base_color_texture: Some(asset_server.load("textures/tile_cursor_range.png")),
            unlit: true,
            alpha_mode: AlphaMode::Blend,
            ..default()
        }),
        // Both sides are drawn, so the winding of the generated line doesn't matter.
        path_line: materials.add(StandardMaterial {
            base_color: PATH_LINE_COLOR,
            unlit: true,
            cull_mode: None,
            ..default()
        }),
        path_line_outline: materials.add(StandardMaterial {
            base_color: PATH_LINE_OUTLINE_COLOR,
            unlit: true,
            cull_mode: None,
            ..default()
        }),
    });
}

pub fn load_sprites(mut commands: Commands, asset_server: Res<AssetServer>) {
    let test = asset_server.load("sprites/test_character.png");
    let test_dead = asset_server.load("sprites/test_character_dead.png");
    let test_monster = asset_server.load("sprites/slime.png");
    let test_monster_dead = asset_server.load("sprites/slime_dead.png");

    commands.insert_resource(TestCharacterSprites {
        _test: test,
        _test_dead: test_dead,
        _test_monster: test_monster,
        _test_monster_dead: test_monster_dead,
    });
    // commands.insert_resource(GameData::load());
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fluid_sides_contain_only_added_directions() {
        let sides = FluidSides::NONE
            .with(EdgeDirection::ALL_DIRECTIONS[0])
            .with(EdgeDirection::ALL_DIRECTIONS[4]);

        let contained: Vec<bool> = EdgeDirection::ALL_DIRECTIONS
            .iter()
            .map(|direction| sides.contains(*direction))
            .collect();
        assert_eq!(vec![true, false, false, false, true, false], contained);
    }

    #[test]
    fn fluid_side_combinations_cover_every_non_empty_set() {
        let combinations: Vec<FluidSides> = FluidSides::all_combinations().collect();

        assert_eq!(63, combinations.len());
        assert!(!combinations.contains(&FluidSides::NONE));
        assert!(combinations.contains(&FluidSides::ALL));
    }

    #[test]
    fn fluid_side_mesh_has_one_quad_per_side() {
        let sides = FluidSides::NONE
            .with(EdgeDirection::ALL_DIRECTIONS[1])
            .with(EdgeDirection::ALL_DIRECTIONS[2]);
        let mesh = generate_fluid_side_mesh(&map::HEX_LAYOUT, 0.4, sides);

        assert_eq!(2 * 4, mesh.count_vertices());
    }
}
