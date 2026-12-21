// Fragment shader of the SpriteMaterial (client/src/sprite_material.rs).
//
// Shades the sprite like a StandardMaterial with alpha mask. Transparent texels next to an
// opaque one (left, right, above or below) are drawn in the outline color instead, unlit,
// which gives an outline one texel thick around the sprite.
// The sprite image needs a transparent margin of at least one texel for the outline to fit.

import bevy_pbr::render::{
    pbr_bindings,
    pbr_fragment::pbr_input_from_standard_material,
    forward_io::{VertexOutput, FragmentOutput},
    pbr_functions::{alpha_discard, apply_pbr_lighting, main_pass_post_lighting_processing},
    pbr_types::STANDARD_MATERIAL_FLAGS_UNLIT_BIT,
};

struct SpriteOutline {
    color: vec4<f32>,
}

@group(constants::MATERIAL_BIND_GROUP) @binding(100) var<uniform> sprite_outline: SpriteOutline;

// Whether the texel of the sprite image at `uv` is opaque.
fn is_opaque(uv: vec2<f32>, alpha_cutoff: f32) -> bool {
    // An explicit level, as the outline is only looked up for some fragments.
    let color = textureSampleLevel(pbr_bindings::base_color_texture, pbr_bindings::base_color_sampler, uv, 0.0);
    return color.a >= alpha_cutoff;
}

// Whether one of the four texels around the texel at `uv` is opaque.
fn borders_sprite(uv: vec2<f32>, alpha_cutoff: f32) -> bool {
    let texel = 1.0 / vec2<f32>(textureDimensions(pbr_bindings::base_color_texture));
    return is_opaque(uv + vec2<f32>(texel.x, 0.0), alpha_cutoff)
        || is_opaque(uv - vec2<f32>(texel.x, 0.0), alpha_cutoff)
        || is_opaque(uv + vec2<f32>(0.0, texel.y), alpha_cutoff)
        || is_opaque(uv - vec2<f32>(0.0, texel.y), alpha_cutoff);
}

@fragment
fn fragment(
    in: VertexOutput,
    @builtin(front_facing) is_front: bool,
) -> FragmentOutput {
    var pbr_input = pbr_input_from_standard_material(in, is_front);
    let alpha_cutoff = pbr_input.material.alpha_cutoff;

    var out: FragmentOutput;
    if pbr_input.material.base_color.a < alpha_cutoff {
        if sprite_outline.color.a <= 0.0 || !borders_sprite(in.uv, alpha_cutoff) {
            discard;
        }
        // Fog and tonemapping still apply, like on the sprite.
        out.color = main_pass_post_lighting_processing(pbr_input, vec4<f32>(sprite_outline.color.rgb, 1.0));
        return out;
    }

    pbr_input.material.base_color = alpha_discard(
        pbr_input.material.flags,
        alpha_cutoff,
        pbr_input.material.base_color
    );

    if (pbr_input.material.flags & STANDARD_MATERIAL_FLAGS_UNLIT_BIT) == 0u {
        out.color = apply_pbr_lighting(pbr_input);
    } else {
        out.color = pbr_input.material.base_color;
    }

    // Fog, alpha premultiplying and tonemapping, like a StandardMaterial.
    out.color = main_pass_post_lighting_processing(pbr_input, out.color);

    return out;
}
