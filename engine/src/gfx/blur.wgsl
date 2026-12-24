// Fullscreen separable Gaussian blur: one pass samples along uniform.direction,
// the composite pass uses a zero direction and therefore returns the input.

struct BlurUniforms {
    direction: vec2<f32>,
    _padding: vec2<f32>,
};

@group(0) @binding(0)
var<uniform> blur: BlurUniforms;

@group(1) @binding(0)
var input_texture: texture_2d<f32>;
@group(1) @binding(1)
var input_sampler: sampler;

struct VertexOutput {
    @builtin(position) position: vec4<f32>,
    @location(0) uv: vec2<f32>,
};

@vertex
fn vs_main(@builtin(vertex_index) vertex: u32) -> VertexOutput {
    var points = array<vec2<f32>, 3>(
        vec2<f32>(-1.0, -1.0),
        vec2<f32>( 3.0, -1.0),
        vec2<f32>(-1.0,  3.0),
    );
    let p = points[vertex];
    var out: VertexOutput;
    out.position = vec4<f32>(p, 0.0, 1.0);
    out.uv = vec2<f32>((p.x + 1.0) * 0.5, 1.0 - (p.y + 1.0) * 0.5);
    return out;
}

@fragment
fn fs_main(in: VertexOutput) -> @location(0) vec4<f32> {
    let d = blur.direction;
    var color = textureSample(input_texture, input_sampler, in.uv) * 0.2270270270;
    color += textureSample(input_texture, input_sampler, in.uv + d) * 0.1945945946;
    color += textureSample(input_texture, input_sampler, in.uv - d) * 0.1945945946;
    color += textureSample(input_texture, input_sampler, in.uv + d * 2.0) * 0.1216216216;
    color += textureSample(input_texture, input_sampler, in.uv - d * 2.0) * 0.1216216216;
    color += textureSample(input_texture, input_sampler, in.uv + d * 3.0) * 0.0540540541;
    color += textureSample(input_texture, input_sampler, in.uv - d * 3.0) * 0.0540540541;
    color += textureSample(input_texture, input_sampler, in.uv + d * 4.0) * 0.0162162162;
    color += textureSample(input_texture, input_sampler, in.uv - d * 4.0) * 0.0162162162;
    return color;
}
