//! The path a unit would walk, shown as a line along the ground that ends in an arrow.
//!
//! The line is one generated mesh, see [path_line_geometry]. Its black outline is a second, slightly larger
//! mesh just behind it.

use crate::load::HighlightMaterials;
use crate::map::HEX_LAYOUT;
use crate::map::map_spawning::{MapTileEntities, surface_height};
use bevy::asset::RenderAssetUsages;
use bevy::light::NotShadowCaster;
use bevy::mesh::{Indices, PrimitiveTopology};
use bevy::prelude::*;
use hexx::HexLayout;
use simulation::{GameMap, Hex};

/// The path to show, from the tile the unit stands on to the tile it would end up on.
/// Shown as a line if it has at least two tiles.
#[derive(Debug, Resource, PartialEq)]
pub struct PathLine {
    pub tiles: Vec<Hex>,
}

/// Marks the entities of the line and of its outline.
#[derive(Component)]
pub(super) struct PathLineMarker;

/// The color of the line.
pub const PATH_LINE_COLOR: Color = Color::srgb(0.4, 1.0, 0.3);

/// The color of the line's outline.
pub const PATH_LINE_OUTLINE_COLOR: Color = Color::BLACK;

/// Width of the line, outline included: a quarter of the distance between two neighboring tile centres.
const LINE_WIDTH: f32 = 1.732_050_8 / 4.0;

/// Width of the outline on each side of the line, in meters.
pub const OUTLINE_WIDTH: f32 = 0.045;

/// The shape of the green line. Its outline is [LineShape::grown] by [OUTLINE_WIDTH].
const LINE_SHAPE: LineShape = LineShape {
    half_width: LINE_WIDTH / 2.0 - OUTLINE_WIDTH,
    lift: 0.02,
    cliff_gap: 0.02,
    start_extension: 0.0,
    arrow_half_width: 0.27,
    arrow_back: 0.3,
    arrow_forward: 0.35,
};

/// The size and placement of a line drawn by [path_line_geometry]. Distances are in meters.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct LineShape {
    /// Half the width of the line's body.
    pub half_width: f32,
    /// How far the line floats above the surfaces it lies on, so it is drawn over them and their highlights.
    pub lift: f32,
    /// How far the vertical pieces at height steps stay off the cliff face, towards the lower tile.
    pub cliff_gap: f32,
    /// How far the line starts behind the centre of the first tile.
    pub start_extension: f32,
    /// Half the width of the arrowhead at its base.
    pub arrow_half_width: f32,
    /// How far before the centre of the last tile the arrowhead's base lies.
    pub arrow_back: f32,
    /// How far past the centre of the last tile the arrowhead's tip lies.
    pub arrow_forward: f32,
}

impl LineShape {
    /// This shape, larger by `amount` on every side, but lying just behind it: lower on the ground and
    /// closer to the cliffs. Used for the outline.
    #[must_use]
    fn grown(self, amount: f32) -> Self {
        let arrow_length = self.arrow_back + self.arrow_forward;
        // Half the angle at the arrow's tip.
        let tip_angle = (self.arrow_half_width / arrow_length).atan();
        let arrow_forward = self.arrow_forward + amount / tip_angle.sin();
        let arrow_back = self.arrow_back + amount;
        Self {
            half_width: self.half_width + amount,
            lift: self.lift * 0.75,
            cliff_gap: self.cliff_gap * 0.5,
            start_extension: self.start_extension + amount,
            // The sides moved outwards by `amount` keep their angle.
            arrow_half_width: (arrow_back + arrow_forward) * tip_angle.tan(),
            arrow_back,
            arrow_forward,
        }
    }
}

/// The triangles of a line, in world space.
#[derive(Debug, Default, Clone, PartialEq)]
pub(super) struct LineGeometry {
    pub positions: Vec<Vec3>,
    /// `x` runs along the line, in meters from its start. `y` runs across it, from 0 on one side to 1 on the other.
    pub uvs: Vec<Vec2>,
    pub indices: Vec<u32>,
    /// The points the line runs through: the tile centres, and two points at every height step.
    pub centre_line: Vec<Vec3>,
    /// The arrowhead's tip and the middle of its base.
    pub arrow_tip: Vec3,
    pub arrow_base: Vec3,
}

/// The line along `path`, given as every tile's centre on the ground with the height of its surface.
///
/// The line runs straight from tile centre to tile centre. Where two tiles differ in height, it goes
/// straight up or down at their shared edge. It ends in an arrowhead on the last tile, pointing the way
/// the path enters that tile. Paths with fewer than two tiles give no line.
#[must_use]
pub(super) fn path_line_geometry(path: &[(Vec2, f32)], shape: LineShape) -> LineGeometry {
    if path.len() < 2 {
        return LineGeometry::default();
    }

    let mut points: Vec<Vec3> = vec![on_ground(path[0], shape.lift)];
    for pair in path.windows(2) {
        let (from, to) = (pair[0], pair[1]);
        if from.1 != to.1 {
            // Off the cliff face, towards the lower tile.
            let lower = if from.1 < to.1 { from.0 } else { to.0 };
            let edge = (from.0 + to.0) / 2.0;
            let step = edge + (lower - edge).normalize_or_zero() * shape.cliff_gap;
            points.push(on_ground((step, from.1), shape.lift));
            points.push(on_ground((step, to.1), shape.lift));
        }
        points.push(on_ground(to, shape.lift));
    }
    let centre_line = points.clone();

    // Each piece's direction on the ground. Vertical pieces keep the direction of the piece before them.
    let mut headings: Vec<Vec2> = Vec::with_capacity(points.len() - 1);
    for pair in points.windows(2) {
        let heading = (pair[1].xz() - pair[0].xz()).try_normalize();
        let previous = headings.last().copied().unwrap_or(Vec2::X);
        headings.push(heading.unwrap_or(previous));
    }
    let last_heading = *headings.last().expect("a path of two tiles has a piece");

    // The body ends where the arrowhead begins, and may start a little behind the first tile.
    let last_centre = *points.last().expect("a path of two tiles has points");
    let arrow_base = last_centre - ground_vector(last_heading) * shape.arrow_back;
    let arrow_tip = last_centre + ground_vector(last_heading) * shape.arrow_forward;
    *points.last_mut().expect("a path of two tiles has points") = arrow_base;
    points[0] -= ground_vector(headings[0]) * shape.start_extension;

    let mut geometry = LineGeometry {
        centre_line,
        arrow_tip,
        arrow_base,
        ..default()
    };

    // The body: a strip with two vertices at every point, mitered at corners.
    let mut length = 0.0;
    for (index, point) in points.iter().enumerate() {
        if index > 0 {
            length += point.distance(points[index - 1]);
        }
        let side = match (index.checked_sub(1), headings.get(index)) {
            (None, Some(heading)) => left(*heading),
            (Some(previous), None) => left(headings[previous]),
            (Some(previous), Some(heading)) => miter(headings[previous], *heading),
            (None, None) => unreachable!("a path of two tiles has a piece"),
        } * shape.half_width;
        let base = geometry.positions.len() as u32;
        geometry.positions.push(*point + ground_vector(side));
        geometry.positions.push(*point - ground_vector(side));
        geometry.uvs.push(Vec2::new(length, 0.0));
        geometry.uvs.push(Vec2::new(length, 1.0));
        if index > 0 {
            geometry
                .indices
                .extend([base - 2, base - 1, base, base - 1, base + 1, base]);
        }
    }

    // The arrowhead.
    let arrow_side = ground_vector(left(last_heading)) * shape.arrow_half_width;
    let base = geometry.positions.len() as u32;
    geometry
        .positions
        .extend([arrow_base + arrow_side, arrow_base - arrow_side, arrow_tip]);
    let tip_length = length + shape.arrow_back + shape.arrow_forward;
    geometry.uvs.extend([
        Vec2::new(length, 0.0),
        Vec2::new(length, 1.0),
        Vec2::new(tip_length, 0.5),
    ]);
    geometry.indices.extend([base, base + 1, base + 2]);

    geometry
}

fn on_ground((position, height): (Vec2, f32), lift: f32) -> Vec3 {
    Vec3::new(position.x, height + lift, position.y)
}

fn ground_vector(direction: Vec2) -> Vec3 {
    Vec3::new(direction.x, 0.0, direction.y)
}

/// The direction to the left of `heading`, on the ground.
fn left(heading: Vec2) -> Vec2 {
    heading.perp()
}

/// The direction and length (for a half width of 1) to the outer corner where a piece going `from` turns `to`.
fn miter(from: Vec2, to: Vec2) -> Vec2 {
    let middle = (left(from) + left(to)).normalize_or(left(from));
    middle / middle.dot(left(from))
}

/// Every tile of `path` with its centre and surface height, as [path_line_geometry] takes it.
/// The surface is the fluid's, if the tile has one, like the tile highlights.
#[must_use]
fn ground_points(path: &[Hex], map: &GameMap, layout: &HexLayout) -> Vec<(Vec2, f32)> {
    path.iter()
        .filter_map(|hex| {
            let tile = map.get_tile(*hex);
            if tile.is_none() {
                error!("Unable to find the path's tile {hex:?}");
            }
            tile.map(|tile| (layout.hex_to_world_pos(*hex), surface_height(tile)))
        })
        .collect()
}

fn line_mesh(geometry: &LineGeometry) -> Mesh {
    Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::default(),
    )
    .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, geometry.positions.clone())
    // The materials are unlit, the normals are only there because the pipeline wants them.
    .with_inserted_attribute(
        Mesh::ATTRIBUTE_NORMAL,
        vec![Vec3::Y; geometry.positions.len()],
    )
    .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, geometry.uvs.clone())
    .with_inserted_indices(Indices::U32(geometry.indices.clone()))
}

/// Replaces the line's meshes whenever [PathLine] changes, and removes them with it.
pub(super) fn on_path_line_change(
    mut commands: Commands,
    existing: Query<Entity, With<PathLineMarker>>,
    path_line: Option<Res<PathLine>>,
    map: Res<GameMap>,
    map_tile_entities: Res<MapTileEntities>,
    materials: Res<HighlightMaterials>,
    mut meshes: ResMut<Assets<Mesh>>,
) {
    for entity in &existing {
        commands.entity(entity).despawn();
    }
    let Some(path_line) = path_line else {
        return;
    };

    let ground = ground_points(&path_line.tiles, &map, &HEX_LAYOUT);
    for (name, shape, material) in [
        ("Path Line", LINE_SHAPE, &materials.path_line),
        (
            "Path Line Outline",
            LINE_SHAPE.grown(OUTLINE_WIDTH),
            &materials.path_line_outline,
        ),
    ] {
        let geometry = path_line_geometry(&ground, shape);
        if geometry.positions.is_empty() {
            return;
        }
        // Not Pickable: clicks go through to the tiles underneath.
        commands.spawn((
            Name::new(name),
            PathLineMarker,
            Mesh3d(meshes.add(line_mesh(&geometry))),
            MeshMaterial3d(material.clone()),
            Transform::default(),
            NotShadowCaster,
            ChildOf(map_tile_entities.map_parent),
        ));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SHAPE: LineShape = LINE_SHAPE;

    fn ground(hexes: &[(Hex, f32)]) -> Vec<(Vec2, f32)> {
        hexes
            .iter()
            .map(|(hex, height)| (HEX_LAYOUT.hex_to_world_pos(*hex), *height))
            .collect()
    }

    fn straight_path(heights: &[f32]) -> Vec<(Vec2, f32)> {
        let hexes: Vec<_> = heights
            .iter()
            .enumerate()
            .map(|(index, height)| (Hex::new(index as i32, 0), *height))
            .collect();
        ground(&hexes)
    }

    fn assert_close(expected: Vec3, actual: Vec3) {
        assert!(
            expected.distance(actual) < 1e-4,
            "expected {expected:?}, got {actual:?}"
        );
    }

    /// An app with a flat map, where [on_path_line_change] runs whenever [PathLine] changes.
    fn app() -> App {
        use hexx::storage::HexagonalMap;
        use simulation::{Id, SpawnTiles, TileData};

        let mut app = App::new();
        app.add_plugins(AssetPlugin::default());
        app.init_asset::<Mesh>();
        app.insert_resource(GameMap {
            radius: 2,
            tiles: HexagonalMap::new(Hex::ZERO, 2, |_| TileData {
                surface: Id::from_name("Grass"),
                height: 1,
                fluid: None,
            }),
            spawn_positions: vec![SpawnTiles::default()],
        });
        let map_parent = app.world_mut().spawn_empty().id();
        app.insert_resource(MapTileEntities {
            map_parent,
            entities: default(),
        });
        app.insert_resource(HighlightMaterials {
            cursor: Handle::default(),
            range: Handle::default(),
            range_medium: Handle::default(),
            range_dark: Handle::default(),
            path_line: Handle::default(),
            path_line_outline: Handle::default(),
            attack_range: Handle::default(),
            attack: Handle::default(),
            attack_hovered: Handle::default(),
            active_unit: Handle::default(),
            player_spawn: Handle::default(),
            enemy_spawn: Handle::default(),
        });
        app.add_systems(
            Update,
            on_path_line_change.run_if(resource_changed_or_removed::<PathLine>),
        );
        app
    }

    fn line_entities(app: &mut App) -> usize {
        app.world_mut()
            .query_filtered::<(), With<PathLineMarker>>()
            .iter(app.world())
            .count()
    }

    #[test]
    fn a_path_is_shown_as_a_line_with_an_outline_and_replaced_or_removed_with_it() {
        let mut app = app();

        app.insert_resource(PathLine {
            tiles: vec![Hex::ZERO, Hex::new(1, 0)],
        });
        app.update();
        assert_eq!(2, line_entities(&mut app));

        app.insert_resource(PathLine {
            tiles: vec![Hex::ZERO, Hex::new(0, 1), Hex::new(0, 2)],
        });
        app.update();
        assert_eq!(2, line_entities(&mut app));

        app.world_mut().remove_resource::<PathLine>();
        app.update();
        assert_eq!(0, line_entities(&mut app));
    }

    #[test]
    fn paths_with_fewer_than_two_tiles_have_no_line() {
        assert!(path_line_geometry(&[], SHAPE).positions.is_empty());
        assert!(
            path_line_geometry(&straight_path(&[1.0]), SHAPE)
                .positions
                .is_empty()
        );
    }

    #[test]
    fn the_line_starts_at_the_first_tile_and_runs_through_every_tile_centre() {
        let path = ground(&[
            (Hex::new(0, 0), 1.0),
            (Hex::new(1, 0), 1.0),
            (Hex::new(1, 1), 1.0),
            (Hex::new(0, 2), 1.0),
        ]);

        let geometry = path_line_geometry(&path, SHAPE);

        let expected: Vec<Vec3> = path
            .iter()
            .map(|point| on_ground(*point, SHAPE.lift))
            .collect();
        assert_eq!(expected, geometry.centre_line);
    }

    #[test]
    fn a_height_step_adds_a_vertical_piece_at_the_shared_edge() {
        let path = straight_path(&[1.0, 2.5]);

        let geometry = path_line_geometry(&path, SHAPE);

        assert_eq!(4, geometry.centre_line.len());
        let (bottom, top) = (geometry.centre_line[1], geometry.centre_line[2]);
        assert_eq!(bottom.xz(), top.xz());
        assert_eq!(1.0 + SHAPE.lift, bottom.y);
        assert_eq!(2.5 + SHAPE.lift, top.y);
        // At the shared edge, just off the cliff of the higher tile.
        let edge = (path[0].0 + path[1].0) / 2.0;
        assert!((bottom.xz().distance(edge) - SHAPE.cliff_gap).abs() < 1e-5);
        assert!(bottom.xz().distance(path[0].0) < edge.distance(path[0].0));
    }

    #[test]
    fn a_drop_has_its_vertical_piece_off_the_cliff_towards_the_lower_tile() {
        let path = straight_path(&[2.5, 1.0]);

        let geometry = path_line_geometry(&path, SHAPE);

        let (top, bottom) = (geometry.centre_line[1], geometry.centre_line[2]);
        assert_eq!(2.5 + SHAPE.lift, top.y);
        assert_eq!(1.0 + SHAPE.lift, bottom.y);
        let edge = (path[0].0 + path[1].0) / 2.0;
        assert!(bottom.xz().distance(path[1].0) < edge.distance(path[1].0));
    }

    #[test]
    fn tiles_of_the_same_height_have_no_vertical_piece() {
        let path = straight_path(&[1.0, 1.0, 1.0]);

        let geometry = path_line_geometry(&path, SHAPE);

        assert_eq!(3, geometry.centre_line.len());
        assert!(
            geometry
                .positions
                .iter()
                .all(|position| position.y == 1.0 + SHAPE.lift)
        );
    }

    #[test]
    fn the_arrowhead_sits_on_the_last_tile_and_points_the_way_the_path_enters_it() {
        let path = ground(&[
            (Hex::new(0, 0), 1.0),
            (Hex::new(1, 0), 1.0),
            (Hex::new(1, 1), 2.0),
        ]);
        let (previous, last) = (path[1], path[2]);
        let entering = (last.0 - previous.0).normalize();

        let geometry = path_line_geometry(&path, SHAPE);

        let centre = on_ground(last, SHAPE.lift);
        assert_close(
            centre + ground_vector(entering) * SHAPE.arrow_forward,
            geometry.arrow_tip,
        );
        assert_close(
            centre - ground_vector(entering) * SHAPE.arrow_back,
            geometry.arrow_base,
        );
        // Both ends stay within the tile.
        let inner_radius = 3.0_f32.sqrt() / 2.0;
        assert!(geometry.arrow_tip.xz().distance(last.0) < inner_radius);
        assert!(geometry.arrow_base.xz().distance(last.0) < inner_radius);
    }

    #[test]
    fn texture_coordinates_grow_steadily_along_the_line() {
        let path = ground(&[
            (Hex::new(0, 0), 1.0),
            (Hex::new(1, 0), 2.0),
            (Hex::new(1, 1), 0.5),
            (Hex::new(0, 2), 0.5),
        ]);

        let geometry = path_line_geometry(&path, SHAPE);

        // The body's vertices come in pairs across the line, then the arrowhead's base and tip.
        let body = &geometry.uvs[..geometry.uvs.len() - 3];
        for pair in body.chunks(2) {
            assert_eq!(pair[0].x, pair[1].x);
            assert_eq!((0.0, 1.0), (pair[0].y, pair[1].y));
        }
        for (pair, points) in body
            .chunks(2)
            .collect::<Vec<_>>()
            .windows(2)
            .zip(geometry.positions.chunks(2).collect::<Vec<_>>().windows(2))
        {
            // As far along as the centre of the line moved, so a texture keeps its scale.
            let moved =
                ((points[1][0] + points[1][1]) / 2.0).distance((points[0][0] + points[0][1]) / 2.0);
            assert!((pair[1][0].x - pair[0][0].x - moved).abs() < 1e-4);
            assert!(pair[1][0].x > pair[0][0].x);
        }
        let tip = geometry.uvs.last().unwrap();
        assert!(tip.x > body.last().unwrap().x);
    }

    #[test]
    fn the_outline_surrounds_the_line_just_behind_it() {
        let outline = SHAPE.grown(OUTLINE_WIDTH);

        assert!(outline.half_width > SHAPE.half_width);
        assert!(outline.arrow_half_width > SHAPE.arrow_half_width);
        assert!(outline.arrow_forward > SHAPE.arrow_forward);
        assert!(outline.arrow_back > SHAPE.arrow_back);
        assert!(outline.lift < SHAPE.lift);
        assert!(outline.cliff_gap < SHAPE.cliff_gap);
        // The arrowhead's sides keep their angle.
        let slope =
            |shape: LineShape| shape.arrow_half_width / (shape.arrow_back + shape.arrow_forward);
        assert!((slope(SHAPE) - slope(outline)).abs() < 1e-5);
    }
}
