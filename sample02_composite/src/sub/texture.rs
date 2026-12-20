use anyhow::*;
use image::GenericImageView;
use wgpu::Limits;

#[derive(Debug)]
pub struct Texture {
    #[allow(unused)]
    pub texture: wgpu::Texture,
    pub view: wgpu::TextureView,
}

impl Texture {
    /// サンプラー1枚を含む最大のテクスチャ数
    pub fn request_max_sampled_textures(limits: &Limits, limit_texture_count: u32) -> u32 {
        std::cmp::min(
            limit_texture_count,
            limits.max_sampled_textures_per_shader_stage,
        )
    }

    /// 最大テクスチャ数
    /// request_max_sampled_texturesと同じだが、名前を変えるとほかのファイルを変更する必要があるので追加で対応する
    pub fn request_max_textures(limits: &Limits, limit_texture_count: u32) -> u32 {
        std::cmp::min(
            limit_texture_count,
            limits.max_sampled_textures_per_shader_stage,
        )
    }

    /// テクスチャ1つに対して1つのサンプラーは不要なので使いまわせるようにする
    pub fn create_sampler(device: &wgpu::Device) -> wgpu::Sampler {
        device.create_sampler(&wgpu::SamplerDescriptor {
            address_mode_u: wgpu::AddressMode::ClampToEdge,
            address_mode_v: wgpu::AddressMode::ClampToEdge,
            address_mode_w: wgpu::AddressMode::ClampToEdge,
            mag_filter: wgpu::FilterMode::Nearest,
            min_filter: wgpu::FilterMode::Nearest,
            mipmap_filter: wgpu::MipmapFilterMode::Nearest,
            ..Default::default()
        })
    }

    pub fn create_empty_texture(
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        format: wgpu::TextureFormat,
    ) -> Self {
        let texture = Self::create_texture(device, 1, 1, format, false);
        let size = wgpu::Extent3d {
            width: 1,
            height: 1,
            depth_or_array_layers: 1,
        };

        // 透明色 (0, 0, 0, 0) または黒などで初期化
        queue.write_texture(
            wgpu::TexelCopyTextureInfo {
                texture: &texture.texture,
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            &[0u8, 0u8, 0u8, 0u8],
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(4),
                rows_per_image: Some(1),
            },
            size,
        );

        texture
    }

    pub fn create_texture(
        device: &wgpu::Device,
        width: u32,
        height: u32,
        format: wgpu::TextureFormat,
        is_offscreen: bool,
    ) -> Self {
        let size = wgpu::Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        };
        let usage = if is_offscreen {
            wgpu::TextureUsages::RENDER_ATTACHMENT
                | wgpu::TextureUsages::TEXTURE_BINDING
                | wgpu::TextureUsages::COPY_SRC
        } else {
            wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST
        };
        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: None,
            size,
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: format,
            usage,
            view_formats: &[],
            texture_binding_view_dimension: None,
        });
        let view = texture.create_view(&wgpu::TextureViewDescriptor::default());

        Self { texture, view }
    }

    pub fn from_bytes(
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        bytes: &[u8],
        format: wgpu::TextureFormat,
        label: &str,
    ) -> Result<Self> {
        let img = image::load_from_memory(bytes)?;
        Self::from_image(device, queue, &img, format, Some(label))
    }

    pub fn from_image(
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        img: &image::DynamicImage,
        format: wgpu::TextureFormat,
        label: Option<&str>,
    ) -> Result<Self> {
        let rgba = Self::convert_image_for_wgpu(img, format)?; // img.to_rgba8();
        let dimensions = img.dimensions();

        let size = wgpu::Extent3d {
            width: dimensions.0,
            height: dimensions.1,
            depth_or_array_layers: 1,
        };
        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label,
            size,
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
            texture_binding_view_dimension: None,
        });

        queue.write_texture(
            wgpu::TexelCopyTextureInfo {
                aspect: wgpu::TextureAspect::All,
                texture: &texture,
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
            },
            &rgba,
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(4 * dimensions.0),
                rows_per_image: Some(dimensions.1),
            },
            size,
        );

        let view = texture.create_view(&wgpu::TextureViewDescriptor::default());

        Ok(Self { texture, view })
    }

    fn convert_image_for_wgpu(
        img: &image::DynamicImage,
        format: wgpu::TextureFormat,
    ) -> Result<Vec<u8>> {
        match format {
            // RGBA 系
            wgpu::TextureFormat::Rgba8Unorm | wgpu::TextureFormat::Rgba8UnormSrgb => {
                let rgba = img.to_rgba8();
                Ok(rgba.into_raw())
            }

            // BGRA 系 (ウィンドウのサーフェ스等でよく使われる。RとBをスワップ)
            wgpu::TextureFormat::Bgra8Unorm | wgpu::TextureFormat::Bgra8UnormSrgb => {
                let mut rgba = img.to_rgba8();
                for pixel in rgba.chunks_exact_mut(4) {
                    pixel.swap(0, 2); // Red と Blue を入れ替え
                }
                Ok(rgba.into_raw())
            }

            // グレースケール (R8)
            wgpu::TextureFormat::R8Unorm => {
                let gray = img.to_luma8();
                Ok(gray.into_raw())
            }

            // グレースケール + アルファ (RG8)
            wgpu::TextureFormat::Rg8Unorm => {
                let gray_alpha = img.to_luma_alpha8();
                Ok(gray_alpha.into_raw())
            }

            // 未対応のフォーマット
            _ => Err(anyhow::anyhow!(
                "convert_image_for_wgpu: Unsupported image format: {:?}",
                format
            )),
        }
    }

    pub fn create_depth_texture(device: &wgpu::Device, width: u32, height: u32) -> Self {
        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("UI Depth Texture"),
            size: wgpu::Extent3d {
                width: width.max(1),
                height: height.max(1),
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Depth32Float,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
            view_formats: &[],
            texture_binding_view_dimension: None,
        });
        let view = texture.create_view(&Default::default());

        Self { texture, view }
    }
}

pub struct DynamicShader {
    pub source: String,
}

impl DynamicShader {
    /// テクスチャ1つに対して1つのサンプラーは不要なので使いまわせるようにする
    #[allow(dead_code)]
    pub fn create_multiple_texture(max_sampled_textures: u32) -> Self {
        // let max_allowed = (limits.max_sampled_textures_per_shader_stage as usize).saturating_sub(1); // サンプラー分を1つ引く例
        // // 最大32枚
        // let texture_count = std::cmp::min(32, max_allowed);

        let texture_count = max_sampled_textures.saturating_sub(1);
        println!(
            "max: {}, Dynamic Texture Count: {}",
            max_sampled_textures, texture_count
        );

        // WGSLシェーダーコードの動的構築
        let mut shader_source = String::new();

        // 共通ヘッダー・頂点シェーダー部分の追加
        shader_source.push_str(
            r#"
struct GlobalUniforms {
    screen_size: vec2<f32>,
}

@group(1) @binding(0)
var<uniform> global_uniforms: GlobalUniforms;

struct VertexInput {
    @location(0) position: vec2<f32>,
    @location(1) tex_coords: vec2<f32>,
}

struct SpriteInstanceInput {
    @location(2) display_position: vec2<f32>,
    @location(3) display_size: vec2<f32>,
    @location(4) uv_offset: vec2<f32>,
    @location(5) uv_size: vec2<f32>,
    @location(6) texture_index: u32,
}

struct VertexOutput {
    @builtin(position) clip_position: vec4<f32>,
    @location(0) tex_coords: vec2<f32>,
    @location(1) @interpolate(flat) texture_index: u32,
}

@vertex
fn vs_main(model: VertexInput, instance: SpriteInstanceInput) -> VertexOutput {
    var out: VertexOutput;
    out.tex_coords = instance.uv_offset + model.tex_coords * instance.uv_size;
    let pixel_pos = instance.display_position + model.position * instance.display_size;
    let ndc_x = (pixel_pos.x / global_uniforms.screen_size.x) * 2.0 - 1.0;
    let ndc_y = 1.0 - (pixel_pos.y / global_uniforms.screen_size.y) * 2.0;
    out.clip_position = vec4<f32>(ndc_x, ndc_y, 0.0, 1.0);
    out.texture_index = instance.texture_index;
    return out;
}
"#,
        );

        // フラグメントシェーダー用のテクスチャ変数宣言を動的に追加
        for i in 0..texture_count {
            shader_source.push_str(&format!(
                "@group(0) @binding({}) var t_texture{}: texture_2d<f32>;\n",
                i, i
            ));
        }
        let sampler_binding_idx = texture_count;
        shader_source.push_str(&format!(
            "@group(0) @binding({}) var s_sampler: sampler;\n",
            sampler_binding_idx
        ));

        // フラグメントシェーダーのメイン関数とswitch文を動的に構築
        shader_source.push_str(
            r#"
@fragment
fn fs_main(in: VertexOutput) -> @location(0) vec4<f32> {
    switch in.texture_index {
"#,
        );

        for i in 1..texture_count {
            shader_source.push_str(&format!(
        "        case {}: {{\n            return textureSample(t_texture{}, s_sampler, in.tex_coords);\n        }}\n",
        i, i
    ));
        }

        shader_source.push_str(&format!(
    "        default: {{\n            return textureSample(t_texture0, s_sampler, in.tex_coords);\n        }}\n"
));

        shader_source.push_str(
            r#"
    }
}
"#,
        );

        DynamicShader {
            source: shader_source,
        }
    }

    pub fn create_dynamic_tilemap_indexed_shader(texture_count: u32) -> Self {
        let mut shader_source = String::new();

        // 頂点入力・出力
        shader_source.push_str(
            r#"
struct VertexInput {
    @location(0) position: vec2<f32>,
    @location(1) screen_uv: vec2<f32>,
    @location(2) map_base_index: u32,
}

struct VertexOutput {
    @builtin(position) clip_position: vec4<f32>,
    @location(0) screen_uv: vec2<f32>,
    @location(1) @interpolate(flat) map_base_index: u32,
}

@vertex
fn vs_main(model: VertexInput) -> VertexOutput {
    var out: VertexOutput;
    out.clip_position = vec4<f32>(model.position, 0.0, 1.0);
    out.screen_uv = model.screen_uv;
    out.map_base_index = model.map_base_index;
    return out;
}
"#,
        );

        // フラグメント部: テクスチャバインディングの動的生成
        for i in 0..texture_count {
            shader_source.push_str(&format!(
                "@group(0) @binding({}) var t_texture{}: texture_2d<f32>;\n",
                i, i
            ));
        }

        let sampler_binding = texture_count;
        shader_source.push_str(&format!(
            "@group(0) @binding({}) var s_sampler: sampler;\n",
            sampler_binding
        ));

        shader_source.push_str(
            r#"
struct AtlasInfo {
    atlas_size: vec2<u32>,
    tile_uv_size: vec2<f32>,
}

struct CameraUniform {
    view_proj: mat3x3<f32>, 
    map_size: vec2<u32>,
    _padding: vec2<u32>,
    atlases: array<AtlasInfo, 8>,
}

@group(1) @binding(0) var<uniform> camera: CameraUniform;
@group(1) @binding(1) var<storage, read> map_data: array<u32>;

@fragment
fn fs_main(in: VertexOutput) -> @location(0) vec4<f32> {
    let world_pos_h = camera.view_proj * vec3<f32>(in.screen_uv, 1.0);
    let world_pos = world_pos_h.xy; 

    let tile_pos = vec2<u32>(floor(world_pos));

    if (world_pos.x < 0.0 || world_pos.y < 0.0 || 
        tile_pos.x >= camera.map_size.x || tile_pos.y >= camera.map_size.y) {
        discard;
    }

    let local_map_index = tile_pos.y * camera.map_size.x + tile_pos.x;
    // 四角形ごとのベースインデックスを加算して参照
    let final_map_index = in.map_base_index + local_map_index;
    let map_data_val = map_data[final_map_index];
    
    // 上位16ビットをテクスチャインデックス、下位16ビットをタイルIDとして解釈
    let tex_index = (map_data_val >> 16u) & 0x7u;
    let tile_id   = map_data_val & 0xFFFFu;

    let atlas = camera.atlases[tex_index];

    let local_uv = fract(world_pos);

    let atlas_x = f32(tile_id % atlas.atlas_size.x);
    let atlas_y = f32(tile_id / atlas.atlas_size.x);
    
    let base_uv = vec2<f32>(atlas_x, atlas_y) * atlas.tile_uv_size;
    let final_uv = base_uv + local_uv * atlas.tile_uv_size;

    switch tex_index {
"#,
        );

        for i in 0..texture_count {
            shader_source.push_str(&format!(
                "        case {}u: {{\n            return textureSample(t_texture{}, s_sampler, final_uv);\n        }}\n",
                i, i
            ));
        }

        shader_source.push_str(
            r#"
        default: {
            discard;
        }
    }
}
"#,
        );

        DynamicShader {
            source: shader_source,
        }
    }
}
