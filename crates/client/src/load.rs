use crate::map;
use bevy::asset::RenderAssetUsages;
use bevy::mesh::{Indices, PrimitiveTopology};
use bevy::prelude::*;
use hexx::{ColumnMeshBuilder, FaceOptions, HexLayout, MeshInfo, UVOptions};
use std::collections::HashMap;

pub struct LoadPlugin;
impl Plugin for LoadPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Startup, (load_materials, load_meshes, load_sprites));
    }
}

#[derive(Debug, Resource)]
pub struct HighlightMaterials {
    pub cursor: Handle<StandardMaterial>,
    pub range: Handle<StandardMaterial>,
    pub path_dot: Handle<StandardMaterial>,
    pub attack: Handle<StandardMaterial>,
    pub active_unit: Handle<StandardMaterial>,
    pub player_spawn: Handle<StandardMaterial>,
    pub enemy_spawn: Handle<StandardMaterial>,
}

#[derive(Debug, Resource)]
pub struct HexagonMeshes {
    pub flat: Handle<Mesh>,
    pub columns: HashMap<u8, Handle<Mesh>>,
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

    commands.insert_resource(HexagonMeshes { flat, columns })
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
        .with_sides_options(FaceOptions {
            uv: UVOptions {
                flip: BVec2 { x: true, y: true },
                rect: hexx::Rect {
                    min: Vec2::ZERO,
                    max: Vec2::new(1.0, height),
                },
                ..Default::default()
            },
            ..Default::default()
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
            base_color: Color::Srgba(Srgba::new(0.0, 1.0, 0.0, 1.0)),
            base_color_texture: Some(asset_server.load("textures/tile_cursor_range.png")),
            unlit: true,
            alpha_mode: AlphaMode::Blend,
            ..default()
        }),
        attack: materials.add(StandardMaterial {
            base_color: Color::Srgba(Srgba::new(1.0, 0.0, 0.0, 1.0)),
            base_color_texture: Some(asset_server.load("textures/tile_cursor_attack.png")),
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
            base_color: Color::Srgba(Srgba::new(0.45, 0.65, 1.0, 1.0)),
            base_color_texture: Some(asset_server.load("textures/tile_cursor_range.png")),
            unlit: true,
            alpha_mode: AlphaMode::Blend,
            ..default()
        }),
        enemy_spawn: materials.add(StandardMaterial {
            base_color: Color::Srgba(Srgba::new(0.55, 0.0, 0.0, 1.0)),
            base_color_texture: Some(asset_server.load("textures/tile_cursor_range.png")),
            unlit: true,
            alpha_mode: AlphaMode::Blend,
            ..default()
        }),
        path_dot: materials.add(StandardMaterial {
            base_color: Color::Srgba(Srgba::new(0.0, 0.0, 1.0, 1.0)),
            base_color_texture: Some(asset_server.load("textures/tile_cursor_path_dot.png")),
            unlit: true,
            alpha_mode: AlphaMode::Blend,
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
