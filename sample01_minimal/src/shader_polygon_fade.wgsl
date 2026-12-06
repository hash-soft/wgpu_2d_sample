// オーバーレイ用
struct FadeUniform {
    color: vec4<f32>, // rgb = フェード色, a = 0.0〜1.0 の不透明度
}
@group(0) @binding(0)
var<uniform> fade: FadeUniform;

// 画面全体を覆う2つの三角形（頂点バッファなしで生成）
@vertex
fn vs_main(@builtin(vertex_index) in_vertex_index: u32) -> @builtin(position) vec4<f32> {
    // 0: (-1, -1), 1: (3, -1), 2: (-1, 3) 
    // これで画面全体を覆う大きな三角形を1つ描画するテクニック
    let x = f32((in_vertex_index << 1u) & 2u);
    let y = f32(in_vertex_index & 2u);
    return vec4<f32>(x * 2.0 - 1.0, y * -2.0 + 1.0, 0.0, 1.0);
}

@fragment
fn fs_main() -> @location(0) vec4<f32> {
    // uniformの色をそのまま返すだけ
    return fade.color;
}
