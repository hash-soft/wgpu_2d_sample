use std::{iter, sync::Arc};

use wgpu::{TextureFormat, util::DeviceExt};
use winit::{
    application::ApplicationHandler,
    event::*,
    event_loop::{ActiveEventLoop, EventLoop, EventLoopProxy},
    keyboard::{KeyCode, PhysicalKey},
    window::Window,
};

#[repr(C)]
#[derive(Copy, Clone, Debug, bytemuck::Pod, bytemuck::Zeroable)]
struct Vertex {
    position: [f32; 3],
    color: [f32; 3],
}

impl Vertex {
    fn desc() -> wgpu::VertexBufferLayout<'static> {
        wgpu::VertexBufferLayout {
            array_stride: std::mem::size_of::<Vertex>() as wgpu::BufferAddress,
            step_mode: wgpu::VertexStepMode::Vertex,
            attributes: &[
                wgpu::VertexAttribute {
                    offset: 0,
                    shader_location: 0,
                    format: wgpu::VertexFormat::Float32x3,
                },
                wgpu::VertexAttribute {
                    offset: std::mem::size_of::<[f32; 3]>() as wgpu::BufferAddress,
                    shader_location: 1,
                    format: wgpu::VertexFormat::Float32x3,
                },
            ],
        }
    }
}

// 左下に配置
const VERTICES: &[Vertex] = &[
    Vertex {
        position: [-0.5, 0.0, 0.0],
        color: [1.0, 0.0, 0.0],
    },
    Vertex {
        position: [-1.0, -1.0, 0.0],
        color: [0.0, 1.0, 0.0],
    },
    Vertex {
        position: [0.0, -1.0, 0.0],
        color: [0.0, 0.0, 1.0],
    },
];

// 右上に配置 左上から下に進み1週する
const VERTICES4: &[Vertex] = &[
    Vertex {
        position: [0.2, 0.8, 0.0],
        color: [1.0, 0.0, 0.0],
    }, // A
    Vertex {
        position: [0.2, 0.2, 0.0],
        color: [0.0, 1.0, 0.0],
    }, // B
    Vertex {
        position: [0.8, 0.2, 0.0],
        color: [1.0, 0.0, 0.0],
    }, // C
    Vertex {
        position: [0.8, 0.8, 0.0],
        color: [0.0, 0.0, 1.0],
    }, // D
];

const INDICES: &[u16] = &[0, 1, 3, 1, 2, 3];

#[derive(Debug)]
pub struct BaseState {
    surface: wgpu::Surface<'static>,
    device: wgpu::Device,
    queue: wgpu::Queue,
    config: wgpu::SurfaceConfiguration,
}

impl BaseState {
    async fn new(window: &Arc<Window>) -> anyhow::Result<Self> {
        let size = window.inner_size();

        let instance = wgpu::Instance::new(wgpu::InstanceDescriptor {
            backends: wgpu::Backends::default(),
            flags: Default::default(),
            memory_budget_thresholds: Default::default(),
            backend_options: Default::default(),
            display: Default::default(),
        });

        let surface = instance.create_surface(window.clone()).unwrap();

        // Adapterを探す
        let adapter = instance
            .request_adapter(&wgpu::RequestAdapterOptions {
                power_preference: wgpu::PowerPreference::default(), // 電力志向
                compatible_surface: Some(&surface), // Surfaceと互換性のあるAdapterを探す
                force_fallback_adapter: false,      // trueなら強制ソフトウェア
                apply_limit_buckets: true,          // ハードウェア固有の制限値を丸める
            })
            .await
            .unwrap();

        // Adapterの情報を出力
        let adapter_info = adapter.get_info();
        println!("=== WGPU Debug Info ===");
        println!("Adapter Info:\n {:#?}", adapter_info);
        let limits = adapter.limits();
        println!("Max 2D texture size: {}", limits.max_texture_dimension_2d);

        // 探したAdapterからDeviceとQueueを作る
        let (device, queue) = adapter
            .request_device(&wgpu::DeviceDescriptor {
                label: Some("sample01"),                    // デバイス特定のためつけておく
                required_features: wgpu::Features::empty(), // 拡張機能不要なのでempty
                experimental_features: wgpu::ExperimentalFeatures::disabled(), // 実験的機能は不要
                required_limits: wgpu::Limits::default(),   // 限界値は標準の制限値
                memory_hints: Default::default(),           // メモリ割り当て方法は標準
                trace: wgpu::Trace::Off,                    // 通常はOff
                ..Default::default()
            })
            .await
            .unwrap();

        // 利用可能モードを取得
        let surface_caps = surface.get_capabilities(&adapter);
        println!("Surface Capabilities:\n {:#?}", surface_caps);
        // ピクセルフォーマットの決定
        let surface_format = surface_caps
            .formats
            .iter()
            .copied()
            .find(|f| f.has_srgb_suffix())
            .unwrap_or(surface_caps.formats[0]);
        println!("Surface Format:\n {:#?}", surface_format);
        // サーフェス情報
        let config = wgpu::SurfaceConfiguration {
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT, // 描画先（レンダリングターゲット）として使用
            format: surface_format,                        // surface_capsから決定したフォーマット
            width: size.width,                             // ウィンドウ内部の幅
            height: size.height,                           // ウィンドウ内部の高さ
            present_mode: wgpu::PresentMode::default(),    // 垂直同期
            alpha_mode: surface_caps.alpha_modes[0], // ウィンドウ背後との合成モード（利用可能な最初のモード）
            view_formats: vec![],                    // ビューフォーマットの追加設定（空）
            desired_maximum_frame_latency: 2,        // 最大フレームレイテンシ
            color_space: wgpu::SurfaceColorSpace::Auto, // カラー空間の自動設定
        };
        surface.configure(&device, &config);
        // SurfaceConfigの出力
        println!("Surface Config:\n {:#?}", config);
        println!("=======================");

        Ok(Self {
            surface,
            device,
            queue,
            config,
        })
    }
}

#[derive(Debug)]
pub struct PipelineState {
    render_pipeline: wgpu::RenderPipeline,
    dyn_render_pipeline: wgpu::RenderPipeline,
    buffer_render_pipeline: wgpu::RenderPipeline,
    vertex_buffer: wgpu::Buffer,
    vertex4_buffer: wgpu::Buffer,
    index4_buffer: wgpu::Buffer,
    num_indices: u32,
}

impl PipelineState {
    fn new(device: &wgpu::Device, format: TextureFormat) -> anyhow::Result<Self> {
        // シェーダの読み込み
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("Shader"),
            source: wgpu::ShaderSource::Wgsl(
                include_str!("shader_polygon_vertex_index.wgsl").into(),
            ),
        });

        // パイプラインの作成
        let render_pipeline_layout =
            device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some("Render Pipeline Layout"),
                bind_group_layouts: &[],
                immediate_size: 0,
            });

        // 位置も色も固定の三角形パイプライン
        let render_pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("Render Pipeline"),
            layout: Some(&render_pipeline_layout),
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("vs_main"), // エントリーポイント
                buffers: &[],                 // 頂点シェーダーに渡したい頂点の型
                compilation_options: Default::default(),
            },
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some("fs_main"),
                targets: &[Some(wgpu::ColorTargetState {
                    format: format, // サーフェスのフォーマット
                    blend: Some(wgpu::BlendState {
                        color: wgpu::BlendComponent::REPLACE,
                        alpha: wgpu::BlendComponent::REPLACE,
                    }),
                    write_mask: wgpu::ColorWrites::ALL, // 書き込む色の指定
                })],
                compilation_options: Default::default(),
            }),
            primitive: wgpu::PrimitiveState {
                topology: wgpu::PrimitiveTopology::TriangleList, // 3つの頂点ごとに1つの三角形を描画する
                strip_index_format: None,
                front_face: wgpu::FrontFace::Ccw,
                cull_mode: Some(wgpu::Face::Back),
                polygon_mode: wgpu::PolygonMode::Fill,
                unclipped_depth: false,
                conservative: false,
            },
            depth_stencil: None,
            multisample: wgpu::MultisampleState {
                count: 1,
                mask: !0,                         // すべてのサンプルを使用
                alpha_to_coverage_enabled: false, // アンチエイリアス
            },
            multiview_mask: None, // 配列レイヤーの数
            cache: None,          // Androidのみ有効
        });

        let shader_dyn = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("Dyn Shader"),
            source: wgpu::ShaderSource::Wgsl(
                include_str!("shader_polygon_vertex_index_color.wgsl").into(),
            ),
        });

        // 位置は固定、色は位置によって変化する三角形パイプライン
        let dyn_render_pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("Dyn Render Pipeline"),
            layout: Some(&render_pipeline_layout),
            vertex: wgpu::VertexState {
                module: &shader_dyn,
                entry_point: Some("vs_main"),
                buffers: &[],
                compilation_options: Default::default(),
            },
            fragment: Some(wgpu::FragmentState {
                module: &shader_dyn,
                entry_point: Some("fs_main"),
                targets: &[Some(wgpu::ColorTargetState {
                    format: format,
                    blend: Some(wgpu::BlendState::REPLACE),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
                compilation_options: Default::default(),
            }),
            primitive: wgpu::PrimitiveState {
                topology: wgpu::PrimitiveTopology::TriangleList,
                strip_index_format: None,
                front_face: wgpu::FrontFace::Ccw,
                cull_mode: Some(wgpu::Face::Back),
                // Setting this to anything other than Fill requires Features::NON_FILL_POLYGON_MODE
                polygon_mode: wgpu::PolygonMode::Fill,
                ..Default::default()
            },
            depth_stencil: None,
            multisample: wgpu::MultisampleState {
                count: 1,
                mask: !0,
                alpha_to_coverage_enabled: false,
            },
            // If the pipeline will be used with a multiview render pass, this
            // tells wgpu to render to just specific texture layers.
            multiview_mask: None,
            cache: None,
        });

        let shader_buffer = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("Dyn Shader"),
            source: wgpu::ShaderSource::Wgsl(
                include_str!("shader_polygon_index_buffer.wgsl").into(),
            ),
        });

        // Vertexを使用したパイプライン
        let buffer_render_pipeline =
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some("Render Pipeline"),
                layout: Some(&render_pipeline_layout),
                vertex: wgpu::VertexState {
                    module: &shader_buffer,
                    entry_point: Some("vs_main"),
                    buffers: &[Some(Vertex::desc())],
                    compilation_options: Default::default(),
                },
                fragment: Some(wgpu::FragmentState {
                    module: &shader_buffer,
                    entry_point: Some("fs_main"),
                    targets: &[Some(wgpu::ColorTargetState {
                        format: format,
                        blend: Some(wgpu::BlendState {
                            color: wgpu::BlendComponent::REPLACE,
                            alpha: wgpu::BlendComponent::REPLACE,
                        }),
                        write_mask: wgpu::ColorWrites::ALL,
                    })],
                    compilation_options: Default::default(),
                }),
                primitive: wgpu::PrimitiveState {
                    topology: wgpu::PrimitiveTopology::TriangleList,
                    strip_index_format: None,
                    front_face: wgpu::FrontFace::Ccw,
                    cull_mode: Some(wgpu::Face::Back),
                    polygon_mode: wgpu::PolygonMode::Fill,
                    unclipped_depth: false,
                    conservative: false,
                },
                depth_stencil: None,
                multisample: wgpu::MultisampleState {
                    count: 1,
                    mask: !0,
                    alpha_to_coverage_enabled: false,
                },
                multiview_mask: None,
                cache: None,
            });

        // 頂点バッファ
        let vertex_buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("Vertex Buffer"),
            contents: bytemuck::cast_slice(VERTICES),
            usage: wgpu::BufferUsages::VERTEX,
        });

        // 4角形頂点バッファ
        let vertex4_buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("Vertex Buffer"),
            contents: bytemuck::cast_slice(VERTICES4),
            usage: wgpu::BufferUsages::VERTEX,
        });

        let index4_buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("Index Buffer"),
            contents: bytemuck::cast_slice(INDICES),
            usage: wgpu::BufferUsages::INDEX,
        });
        let num_indices = INDICES.len() as u32;

        Ok(Self {
            render_pipeline,
            dyn_render_pipeline,
            buffer_render_pipeline,
            vertex_buffer,
            vertex4_buffer,
            index4_buffer,
            num_indices,
        })
    }
}

struct InitBuilder {
    window: Arc<Window>,
    base: Option<BaseState>,
    pipeline: Option<PipelineState>,
}

impl InitBuilder {
    fn new(window: Arc<Window>) -> Self {
        Self {
            window,
            base: None,
            pipeline: None,
        }
    }

    fn window_event(
        &mut self,
        event_loop: &ActiveEventLoop,
        _window_id: winit::window::WindowId,
        event: WindowEvent,
    ) {
        match event {
            WindowEvent::Resized(size) => {
                if size.width > 0 && size.height > 0 {
                    let Some(base) = &mut self.base else {
                        return;
                    };
                    base.config.width = size.width;
                    base.config.height = size.height;
                    base.surface.configure(&base.device, &base.config);
                }
            }
            WindowEvent::RedrawRequested => match self.render() {
                Ok(_) => {}
                Err(e) => {
                    log::error!("{e}");
                    event_loop.exit();
                }
            },
            _ => {}
        }
    }

    fn render(&mut self) -> anyhow::Result<()> {
        let Some(base) = &self.base else {
            return Ok(());
        };
        // 画面に出力するsurfaceを取得
        let output = match base.surface.get_current_texture() {
            wgpu::CurrentSurfaceTexture::Success(surface_texture) => surface_texture,
            wgpu::CurrentSurfaceTexture::Suboptimal(surface_texture) => surface_texture,
            wgpu::CurrentSurfaceTexture::Timeout
            | wgpu::CurrentSurfaceTexture::Occluded
            | wgpu::CurrentSurfaceTexture::Validation => {
                return Ok(());
            }
            wgpu::CurrentSurfaceTexture::Outdated => {
                // SurfaceConfigの再構築
                base.surface.configure(&base.device, &base.config);
                return Ok(());
            }
            wgpu::CurrentSurfaceTexture::Lost => {
                // 復帰可能なら復帰を試みる
                anyhow::bail!("Lost device");
            }
        };
        // アクセスするためのビューを作成
        let view = output
            .texture
            .create_view(&wgpu::TextureViewDescriptor::default());

        // 描画コマンドを記録するためのコマンドエンコーダを作成
        let mut encoder = base
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("Render Encoder"),
            });

        {
            // レンダーパス開始
            let _render_pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("Render Pass"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &view,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        // 分かりやすいよう段階で色を変える
                        // 一瞬でほぼわからないが
                        load: wgpu::LoadOp::Clear(wgpu::Color {
                            r: 0.9,
                            g: 0.2,
                            b: 0.3,
                            a: 1.0,
                        }),
                        store: wgpu::StoreOp::Store,
                    },
                    depth_slice: None, // テクスチャにレンダリングを行うための設定
                })],
                depth_stencil_attachment: None, // 深度バッファやステンシルバッファの設定
                occlusion_query_set: None,      // 見えないオブジェクトをスキップするためのクエリ
                timestamp_writes: None,         // 処理計測のタイムスタンプの書き込み先
                multiview_mask: None,           // マルチビュー機能のためのマスク
            });
        }

        base.queue.submit(iter::once(encoder.finish()));
        base.queue.present(output);

        Ok(())
    }
}

#[derive(Debug)]
enum InitStep {
    Base,
    Ready,
}

#[derive(Debug)]
pub struct Resources {
    window: Arc<Window>,
    surface: wgpu::Surface<'static>,
    device: wgpu::Device,
    queue: wgpu::Queue,
    config: wgpu::SurfaceConfiguration,
    render_pipeline: wgpu::RenderPipeline,
    dyn_render_pipeline: wgpu::RenderPipeline,
    buffer_render_pipeline: wgpu::RenderPipeline,
    vertex_buffer: wgpu::Buffer,
    vertex4_buffer: wgpu::Buffer,
    index4_buffer: wgpu::Buffer,
    num_indices: u32,
}

impl Resources {
    fn window_event(
        &mut self,
        event_loop: &ActiveEventLoop,
        _window_id: winit::window::WindowId,
        event: WindowEvent,
    ) {
        match event {
            WindowEvent::Resized(size) => self.resize(size.width, size.height),
            WindowEvent::RedrawRequested => match self.render() {
                Ok(_) => {}
                Err(e) => {
                    log::error!("{e}");
                    event_loop.exit();
                }
            },
            WindowEvent::KeyboardInput {
                event:
                    KeyEvent {
                        physical_key: PhysicalKey::Code(code),
                        state: key_state,
                        ..
                    },
                ..
            } => self.handle_key(event_loop, code, key_state.is_pressed()),
            _ => {}
        }
    }

    pub fn resize(&mut self, width: u32, height: u32) {
        if width > 0 && height > 0 {
            self.config.width = width;
            self.config.height = height;
            self.surface.configure(&self.device, &self.config);
        }
    }

    fn handle_key(&mut self, event_loop: &ActiveEventLoop, key: KeyCode, pressed: bool) {
        match (key, pressed) {
            (KeyCode::Escape, true) => event_loop.exit(),
            _ => {}
        }
    }

    fn render(&mut self) -> anyhow::Result<()> {
        // 画面に出力するsurfaceを取得
        let output = match self.surface.get_current_texture() {
            wgpu::CurrentSurfaceTexture::Success(surface_texture) => surface_texture,
            wgpu::CurrentSurfaceTexture::Suboptimal(surface_texture) => surface_texture,
            wgpu::CurrentSurfaceTexture::Timeout
            | wgpu::CurrentSurfaceTexture::Occluded
            | wgpu::CurrentSurfaceTexture::Validation => {
                return Ok(());
            }
            wgpu::CurrentSurfaceTexture::Outdated => {
                // SurfaceConfigの再構築
                self.surface.configure(&self.device, &self.config);
                return Ok(());
            }
            wgpu::CurrentSurfaceTexture::Lost => {
                anyhow::bail!("Lost device");
            }
        };
        // アクセスするためのビューを作成
        let view = output
            .texture
            .create_view(&wgpu::TextureViewDescriptor::default());

        // 描画コマンドを記録するためのコマンドエンコーダを作成
        let mut encoder = self
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("Render Encoder"),
            });

        {
            // レンダーパス開始
            let mut render_pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("Render Pass"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &view,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        // パスの開始時と終了時の操作
                        load: wgpu::LoadOp::Clear(wgpu::Color {
                            r: 0.1,
                            g: 0.2,
                            b: 0.3,
                            a: 1.0,
                        }),
                        store: wgpu::StoreOp::Store,
                    },
                    depth_slice: None, // テクスチャにレンダリングを行うための設定
                })],
                depth_stencil_attachment: None, // 深度バッファやステンシルバッファの設定
                occlusion_query_set: None,      // 見えないオブジェクトをスキップするためのクエリ
                timestamp_writes: None,         // 処理計測のタイムスタンプの書き込み先
                multiview_mask: None,           // マルチビュー機能のためのマスク
            });

            // これで描画範囲を指定する
            //render_pass.set_viewport(100.0, 100.0, 600.0, 400.0, 0.0, 0.0);

            // パイプライン設定
            render_pass.set_pipeline(&self.render_pipeline);
            // 頂点バッファなしで描画
            render_pass.draw(0..3, 0..1);

            // dyn_render_pipeline
            render_pass.set_pipeline(&self.dyn_render_pipeline);
            render_pass.draw(0..3, 0..1);

            // buffer_render_pipeline
            render_pass.set_pipeline(&self.buffer_render_pipeline);
            render_pass.set_vertex_buffer(0, self.vertex_buffer.slice(..));
            render_pass.draw(0..3, 0..1);

            render_pass.set_vertex_buffer(0, self.vertex4_buffer.slice(..));
            render_pass.set_index_buffer(self.index4_buffer.slice(..), wgpu::IndexFormat::Uint16);
            render_pass.draw_indexed(0..self.num_indices, 0, 0..1);
        }

        // コマンドを実行
        self.queue.submit(iter::once(encoder.finish()));
        // サーフェスに反映
        self.queue.present(output);

        Ok(())
    }
}

#[derive(Default)]
struct State {
    // 初期化時に使用する
    init: Option<(InitStep, InitBuilder)>,
    resources: Option<Resources>,
}

struct App {
    #[allow(unused)]
    proxy: EventLoopProxy<State>,
    state: State,
    focused: bool,
}

impl App {
    pub fn new(proxy: EventLoopProxy<State>) -> Self {
        Self {
            proxy,
            state: State::default(),
            focused: false,
        }
    }

    fn window_minimized(window: &Arc<Window>) -> bool {
        let size = window.inner_size();
        size.width == 0 || size.height == 0
    }
}

impl ApplicationHandler<State> for App {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        // Android等では複数回呼ばれる可能性があるためガードする
        if self.state.init.is_some() || self.state.resources.is_some() {
            return;
        }

        let window_attributes = Window::default_attributes()
            .with_inner_size(winit::dpi::PhysicalSize::new(800, 600))
            .with_visible(false);
        let window = Arc::new(event_loop.create_window(window_attributes).unwrap());
        window.set_visible(true);

        // ネイティブの場合はBase作成を同期で行っておく
        let mut builder = InitBuilder::new(window);
        builder.base = Some(pollster::block_on(BaseState::new(&builder.window)).unwrap());
        self.state.init = Some((InitStep::Base, builder));
        //window.request_redraw();
    }

    fn user_event(&mut self, _event_loop: &ActiveEventLoop, _event: State) {}

    fn about_to_wait(&mut self, _event_loop: &ActiveEventLoop) {
        if !self.focused {
            return;
        }

        if let Some(resources) = &self.state.resources {
            if !Self::window_minimized(&resources.window) {
                resources.window.request_redraw();
            }
            return;
        }

        let Some(init) = self.state.init.as_mut() else {
            return;
        };
        if Self::window_minimized(&init.1.window) {
            return;
        }

        match init.0 {
            InitStep::Base => {
                let Some(base) = &init.1.base else {
                    return;
                };
                let pipeline = PipelineState::new(&base.device, base.config.format).unwrap();
                init.0 = InitStep::Ready;
                init.1.pipeline = Some(pipeline);
                init.1.window.request_redraw();
            }
            InitStep::Ready => {
                // 統合
                let Some(base) = init.1.base.take() else {
                    return;
                };
                let Some(pipeline) = init.1.pipeline.take() else {
                    return;
                };

                let resources = Resources {
                    window: init.1.window.clone(),
                    surface: base.surface,
                    device: base.device,
                    queue: base.queue,
                    config: base.config,
                    render_pipeline: pipeline.render_pipeline,
                    dyn_render_pipeline: pipeline.dyn_render_pipeline,
                    buffer_render_pipeline: pipeline.buffer_render_pipeline,
                    vertex_buffer: pipeline.vertex_buffer,
                    vertex4_buffer: pipeline.vertex4_buffer,
                    index4_buffer: pipeline.index4_buffer,
                    num_indices: pipeline.num_indices,
                };

                resources.window.request_redraw();
                self.state.resources = Some(resources);
                self.state.init = None;
            }
        }
    }

    fn exiting(&mut self, _event_loop: &ActiveEventLoop) {
        self.state.init = None;
        self.state.resources = None;
    }

    fn window_event(
        &mut self,
        event_loop: &ActiveEventLoop,
        window_id: winit::window::WindowId,
        event: WindowEvent,
    ) {
        // 共通処理のイベント
        match event {
            WindowEvent::CloseRequested => {
                event_loop.exit();
                return;
            }
            WindowEvent::Focused(focused) => self.focused = focused,
            _ => {}
        }

        if let Some(resources) = &mut self.state.resources {
            resources.window_event(event_loop, window_id, event);
            return;
        }

        if let Some(init) = &mut self.state.init {
            init.1.window_event(event_loop, window_id, event);
        }
    }
}

pub fn run() -> anyhow::Result<()> {
    env_logger::init();

    let event_loop = EventLoop::with_user_event().build()?;
    let proxy = event_loop.create_proxy();
    let mut app = App::new(proxy);
    event_loop.run_app(&mut app)?;

    Ok(())
}
