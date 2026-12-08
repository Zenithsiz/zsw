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
    pos_matrix: mat3x2<f32>,
    // TODO: Until wgpu supports `uniform_buffer_standard_layout`,
    //       we need this padding to ensure that `images` has an
    //       alignment of 16 bytes.
    //       This should also be an `array<u32, 2>` to fit the actual
    //       padding, but that has an alignment of 16 bytes too, so
    //       just a single u32 is enough to move the next field into
    //       alignment.
    padding: u32,
    images: ImagesUniforms,
}

/// Uniforms
@group(0) @binding(0)
var<uniform> uniforms: Uniforms;

/// Vertex output
struct VertexOutput {
    @builtin(position) pos: vec4<f32>,

    @location(0) prev_uvs: vec2<f32>,
    @location(1) cur_uvs: vec2<f32>,
    @location(2) next_uvs: vec2<f32>,
}

@vertex
fn vs_main(@location(0) pos: vec2<f32>, @location(1) uvs: vec2<f32>) -> VertexOutput {
    var out: VertexOutput;
    out.pos = vec4(uniforms.pos_matrix * vec3(pos, 1.0), 0.0, 1.0);

    // TODO: Remove this line once `naga` doesn't panic.
    var uniforms = uniforms;

    out.prev_uvs = uniforms.images.prev.uvs_matrix * vec3(uvs, 1.0);
    out.cur_uvs = uniforms.images.cur.uvs_matrix * vec3(uvs, 1.0);
    out.next_uvs = uniforms.images.next.uvs_matrix * vec3(uvs, 1.0);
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

@fragment
fn fs_main(in: VertexOutput) -> @location(0) vec4<f32> {
    let prev_color = textureSample(prev_image, image_sampler, in.prev_uvs);
    let cur_color = textureSample(cur_image, image_sampler, in.cur_uvs);
    let next_color = textureSample(next_image, image_sampler, in.next_uvs);

    var color =
        (prev_color.rgb * uniforms.images.prev.alpha + cur_color.rgb * uniforms.images.cur.alpha
            + next_color.rgb * uniforms.images.next.alpha);
    return vec4(color, 1.0);
}
