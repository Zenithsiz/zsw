//! None shader

/// Image uniforms
struct ImageUniforms {
    uvs_matrix: mat3x2<f32>,
    alpha: f32,
}

/// Images uniforms
struct ImagesUniforms {
    prev: ImageUniforms,
    cur: ImageUniforms,
    next: ImageUniforms,
}

/// Uniforms
struct Uniforms {
    pos_matrix: mat4x4<f32>,
    images: ImagesUniforms,
}

/// Uniforms
@group(0) @binding(0)
var<uniform> uniforms: Uniforms;

/// Vertex output
struct VertexOutput {
    @builtin(position) pos: vec4<f32>,

    @location(0) uvs: vec2<f32>,
}

@vertex
fn vs_main(@location(0) pos: vec2<f32>, @location(1) uvs: vec2<f32>) -> VertexOutput {
    var out: VertexOutput;
    out.pos = uniforms.pos_matrix * vec4<f32>(pos, 0.0, 1.0);
    out.uvs = uvs;
    return out;
}

// Image
@group(1) @binding(0)
var prev_image: texture_2d<f32>;
@group(1) @binding(1)
var cur_image: texture_2d<f32>;
@group(1) @binding(2)
var next_image: texture_2d<f32>;
@group(1) @binding(3)
var image_sampler: sampler;

fn image_sample(
    in_uvs: vec2<f32>,
    image: texture_2d<f32>,
    image_uniforms: ImageUniforms,
) -> vec4<f32> {
    var uvs = image_uniforms.uvs_matrix * vec3(in_uvs, 1.0);
    let color = textureSample(image, image_sampler, uvs);
    return vec4(color.rgb, image_uniforms.alpha);
}

@fragment
fn fs_main(in: VertexOutput) -> @location(0) vec4<f32> {
    let prev_color = image_sample(in.uvs, prev_image, uniforms.images.prev);
    let cur_color = image_sample(in.uvs, cur_image, uniforms.images.cur);
    let next_color = image_sample(in.uvs, next_image, uniforms.images.next);

    var color = (prev_color.rgb * prev_color.a + cur_color.rgb * cur_color.a
            + next_color.rgb * next_color.a);

    return vec4(color, 1.0);
}
