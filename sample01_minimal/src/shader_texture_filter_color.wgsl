// ノイズフィルターの最小構成シェーダー

struct GlobalUniforms {
    screen_size: vec2<f32>,
}

struct ColorFilter {
    matrix: mat4x4<f32>,
    offset: vec4<f32>,
}

@group(0) @binding(0)
var<uniform> global_uniforms: GlobalUniforms;
// fragment用
@group(0) @binding(1)
var<uniform> palette: array<ColorFilter, 64>;

struct SpriteInstanceInput {
    @location(0) display_position: vec2<f32>,
    @location(1) display_size: vec2<f32>,
    @location(2) uv_offset: vec2<f32>,
    @location(3) uv_size: vec2<f32>,
    @location(4) texture_index: u32,
    @location(5) opacity: f32,
    @location(6) color_index: u32,
}

struct VertexOutput {
    @builtin(position) clip_position: vec4<f32>,
    @location(0) tex_coords: vec2<f32>,
    @interpolate(flat)
    @location(1) texture_index: u32,
    @interpolate(flat)
    @location(2) opacity: f32,
    @interpolate(flat)
    @location(3) color_index: u32,
}

const VERTEX_POSITIONS = array<vec2<f32>, 4>(
        vec2<f32>(0.0, 0.0),
        vec2<f32>(0.0, 1.0),
        vec2<f32>(1.0, 0.0),
        vec2<f32>(1.0, 1.0),
    );

@vertex
fn vs_main(
    @builtin(vertex_index) in_vertex_index: u32,
    instance: SpriteInstanceInput,
) -> VertexOutput {
    var out: VertexOutput;

    let local_uv = VERTEX_POSITIONS[in_vertex_index];
    out.tex_coords = instance.uv_offset + local_uv * instance.uv_size;

    let pixel_pos = instance.display_position + local_uv * instance.display_size;

    let ndc_x = (pixel_pos.x / global_uniforms.screen_size.x) * 2.0 - 1.0;
    let ndc_y = 1.0 - (pixel_pos.y / global_uniforms.screen_size.y) * 2.0;

    out.clip_position = vec4<f32>(ndc_x, ndc_y, 0.0, 1.0);
    out.texture_index = instance.texture_index;
    out.opacity = instance.opacity;
    out.color_index = instance.color_index;

    return out;
}

@group(1) @binding(0)
var t_texture0: texture_2d<f32>;
@group(2) @binding(0)
var s_sampler: sampler;

@fragment
fn fs_main(in: VertexOutput) -> @location(0) vec4<f32> {
    var tex_color: vec4<f32>;

    switch in.texture_index {
        case 0 { tex_color = textureSample(t_texture0, s_sampler, in.tex_coords); }
        default {
            discard;
            break;
        }
    }

    // カラーフィルター
    let color = palette[in.color_index];
    tex_color = color.matrix * tex_color + color.offset;

    return vec4<f32>(tex_color.rgb, tex_color.a * in.opacity);
}
