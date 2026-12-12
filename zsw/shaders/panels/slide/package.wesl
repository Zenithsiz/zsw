//! None shader

/// Uniforms
struct Uniforms {
    pos_matrix: mat3x2<f32>,
    uvs_matrix: mat3x2<f32>,
}

// Uniforms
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
    out.pos = vec4(uniforms.pos_matrix * vec3(pos, 1.0), 0.0, 1.0);
    out.uvs = uniforms.uvs_matrix * vec3(uvs, 1.0);
    return out;
}

// Image
@group(1) @binding(0)
var image: texture_2d<f32>;
@group(1) @binding(1)
var image_sampler: sampler;

@fragment
fn fs_main(in: VertexOutput) -> @location(0) vec4<f32> {
    let color = textureSample(image, image_sampler, in.uvs);
    return vec4(color.rgb, 1.0);
}
