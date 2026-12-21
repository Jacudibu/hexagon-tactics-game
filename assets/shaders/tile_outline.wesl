// Fragment shader of the TileMaterial (client/src/tile_material.rs).
//
// Shades the surface like a StandardMaterial and draws the tile outline on top:
// - on top faces along the six edges of the hexagon,
// - on side faces along the vertical edges at the hexagon's corners.
// The outline has a fixed width in meters, measured on the face it's drawn on.

import bevy_pbr::render::{
    pbr_functions::alpha_discard,
    pbr_fragment::pbr_input_from_standard_material,
    mesh_functions::get_world_from_local,
    forward_io::{VertexOutput, FragmentOutput},
    pbr_functions::{apply_pbr_lighting, main_pass_post_lighting_processing},
    pbr_types::STANDARD_MATERIAL_FLAGS_UNLIT_BIT,
};

struct TileOutline {
    color: vec4<f32>,
    width: f32,
    hex_size: f32,
}

@group(constants::MATERIAL_BIND_GROUP) @binding(100) var<uniform> tile_outline: TileOutline;

const SQRT_3: f32 = 1.7320508;

// Distance from `p` to the nearest edge of a pointy hexagon centered at the origin, positive inside.
fn distance_to_hex_edge(p: vec2<f32>, size: f32) -> f32 {
    let q = abs(p);
    let inradius = size * SQRT_3 * 0.5;
    // Edge normals of a pointy hexagon are (1, 0) and (1/2, sqrt(3)/2), mirrored into every quadrant.
    return inradius - max(q.x, dot(q, vec2<f32>(0.5, SQRT_3 * 0.5)));
}

// Distance from `p` to the nearest corner of a pointy hexagon centered at the origin.
fn distance_to_hex_corner(p: vec2<f32>, size: f32) -> f32 {
    let q = abs(p);
    // The corners in the first quadrant, all others are mirrored.
    let side_corner = vec2<f32>(SQRT_3 * 0.5, 0.5) * size;
    let pointy_corner = vec2<f32>(0.0, 1.0) * size;
    return min(distance(q, side_corner), distance(q, pointy_corner));
}

// How much of this fragment is covered by the outline, from 0 to 1.
fn outline_coverage(in: VertexOutput) -> f32 {
    if tile_outline.width <= 0.0 {
        return 0.0;
    }

    // Tile meshes are centered on their tile, so the mesh origin is the center of the hexagon.
    let mesh_origin = get_world_from_local(in.instance_index)[3].xyz;
    let local = in.world_position.xz - mesh_origin.xz;

    let edge = distance_to_hex_edge(local, tile_outline.hex_size);
    let corner = distance_to_hex_corner(local, tile_outline.hex_size);
    let is_top_face = abs(in.world_normal.y) > 0.5;
    let distance = select(corner, edge, is_top_face);

    // Smooth the border of the outline over about a pixel.
    let smoothing = fwidth(distance);
    return 1.0 - smoothstep(tile_outline.width - smoothing, tile_outline.width + smoothing, distance);
}

// Draws the outline color over the surface color (straight alpha).
fn draw_outline(surface: vec4<f32>, coverage: f32) -> vec4<f32> {
    let outline_alpha = tile_outline.color.a * coverage;
    let alpha = outline_alpha + surface.a * (1.0 - outline_alpha);
    let rgb = (tile_outline.color.rgb * outline_alpha + surface.rgb * surface.a * (1.0 - outline_alpha))
        / max(alpha, 0.00001);
    return vec4<f32>(rgb, alpha);
}

@fragment
fn fragment(
    in: VertexOutput,
    @builtin(front_facing) is_front: bool,
) -> FragmentOutput {
    var pbr_input = pbr_input_from_standard_material(in, is_front);

    pbr_input.material.base_color = alpha_discard(
        pbr_input.material.flags,
        pbr_input.material.alpha_cutoff,
        pbr_input.material.base_color
    );

    var out: FragmentOutput;
    if (pbr_input.material.flags & STANDARD_MATERIAL_FLAGS_UNLIT_BIT) == 0u {
        out.color = apply_pbr_lighting(pbr_input);
    } else {
        out.color = pbr_input.material.base_color;
    }

    out.color = draw_outline(out.color, outline_coverage(in));

    // Fog, alpha premultiplying and tonemapping, like a StandardMaterial.
    out.color = main_pass_post_lighting_processing(pbr_input, out.color);

    return out;
}
