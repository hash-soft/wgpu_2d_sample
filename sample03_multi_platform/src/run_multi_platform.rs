use std::{iter, sync::Arc};

use wgpu::{TextureFormat, util::DeviceExt};
use winit::{
    application::ApplicationHandler,
    event::*,
    event_loop::{ActiveEventLoop, EventLoop},
    keyboard::{KeyCode, PhysicalKey},
    window::Window,
};

#[cfg(target_arch = "wasm32")]
use wasm_bindgen::UnwrapThrowExt;
#[cfg(target_arch = "wasm32")]
use wasm_bindgen::prelude::*;

#[derive(Debug)]
pub struct DeviceParams {
    max_texture_dimension_2d: u32,
}

impl DeviceParams {
    pub fn new(max_texture_dimension_2d: u32) -> Self {
        Self {
            max_texture_dimension_2d,
        }
    }

    pub fn max_texture_dimension_2d(&self) -> u32 {
        self.max_texture_dimension_2d
    }
}

#[repr(C)]
#[derive(Copy, Clone, Debug, bytemuck::Pod, bytemuck::Zeroable)]
struct VertexUniforms {
    screen_size: [f32; 2],
    _padding: [f32; 2], // webgl対策
}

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

#[derive(Debug)]
struct SurfaceState {
    surface: wgpu::Surface<'static>,
    config: wgpu::SurfaceConfiguration,
}

#[derive(Debug)]
pub struct BaseState {
    params: DeviceParams,
    instance: wgpu::Instance,
    adapter: wgpu::Adapter,
    surface_state: Option<SurfaceState>,
    device: wgpu::Device,
    queue: wgpu::Queue,
}

impl BaseState {
    async fn new(window: &Arc<Window>) -> anyhow::Result<Self> {
        let instance = wgpu::Instance::new(wgpu::InstanceDescriptor {
            // デスクトップではPRIMARYを使用し、利用可能な優先backendをwgpuに選択させる
            #[cfg(all(not(target_arch = "wasm32"), not(target_os = "android")))]
            backends: wgpu::Backends::PRIMARY,
            // AndroidではVulkanのみを使用する。Android 7以下は対象外で、fallbackは不要
            #[cfg(target_os = "android")]
            backends: wgpu::Backends::VULKAN,
            // wasmではWebGLのみを使用する。WebGPUを使うほどでもないためWebGL一択とする
            #[cfg(target_arch = "wasm32")]
            backends: wgpu::Backends::GL,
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
        log::info!("=== WGPU Debug Info ===");
        log::info!("Adapter Info:\n {:#?}", adapter_info);
        let adapter_limits: wgpu::Limits = adapter.limits();
        log::info!("Adapter Limits:\n {:#?}", adapter_limits);

        // 探したAdapterからDeviceとQueueを作る
        let (device, queue) = adapter
            .request_device(&wgpu::DeviceDescriptor {
                label: Some("sample01"),                    // デバイス特定のためつけておく
                required_features: wgpu::Features::empty(), // 拡張機能不要なのでempty
                experimental_features: wgpu::ExperimentalFeatures::disabled(), // 実験的機能は不要
                required_limits: if cfg!(target_arch = "wasm32") {
                    // .using_resolution(adapter_limits)を行っておけば 2048 以上のテクスチャを使うことも可能
                    wgpu::Limits::downlevel_webgl2_defaults()
                } else {
                    wgpu::Limits::default()
                },
                memory_hints: Default::default(), // メモリ割り当て方法は標準
                trace: wgpu::Trace::Off,          // 通常はOff
                ..Default::default()
            })
            .await
            .unwrap();

        let device_limits = device.limits();
        log::info!("Device Limits:\n {:#?}", device_limits);
        // こっちがdeviceで使用可能なテクスチャサイズ
        log::info!(
            "Max 2D device texture size: {}",
            device_limits.max_texture_dimension_2d
        );
        let max_texture_dimension_2d = device.limits().max_texture_dimension_2d;
        let params = DeviceParams::new(max_texture_dimension_2d);
        let surface_state =
            Self::create_surface_state(surface, &adapter, &device, &params, window.inner_size());
        log::info!("=======================");

        Ok(Self {
            params,
            instance,
            adapter,
            surface_state: Some(surface_state),
            device,
            queue,
        })
    }

    fn create_surface_state(
        surface: wgpu::Surface<'static>,
        adapter: &wgpu::Adapter,
        device: &wgpu::Device,
        params: &DeviceParams,
        size: winit::dpi::PhysicalSize<u32>,
    ) -> SurfaceState {
        let max_texture_dimension_2d = params.max_texture_dimension_2d();

        // 利用可能モードを取得
        let surface_caps = surface.get_capabilities(adapter);
        log::info!("Surface Capabilities:\n {:#?}", surface_caps);
        // ピクセルフォーマットの決定
        let surface_format = surface_caps
            .formats
            .iter()
            .copied()
            .find(|f| matches!(f, TextureFormat::Rgba8Unorm | TextureFormat::Bgra8Unorm))
            .unwrap_or(surface_caps.formats[0]);
        log::info!("Surface Format:\n {:#?}", surface_format);
        // サーフェス情報
        let config = wgpu::SurfaceConfiguration {
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT, // 描画先（レンダリングターゲット）として使用
            format: surface_format,                        // surface_capsから決定したフォーマット
            width: size.width.min(max_texture_dimension_2d), // ウィンドウ内部の幅
            height: size.height.min(max_texture_dimension_2d), // ウィンドウ内部の高さ
            present_mode: wgpu::PresentMode::default(),    // 垂直同期
            alpha_mode: surface_caps.alpha_modes[0], // ウィンドウ背後との合成モード（利用可能な最初のモード）
            view_formats: vec![],                    // ビューフォーマットの追加設定（空）
            desired_maximum_frame_latency: 2,        // 最大フレームレイテンシ
            color_space: wgpu::SurfaceColorSpace::Auto, // カラー空間の自動設定
        };
        if config.width > 0 && config.height > 0 {
            surface.configure(device, &config);
        }
        // SurfaceConfigの出力
        log::info!("Surface Config:\n {:#?}", config);

        SurfaceState { surface, config }
    }

    fn suspend_surface(&mut self) {
        log::info!("suspend surface");
        self.surface_state = None;
    }

    fn resume_surface(&mut self, window: &Arc<Window>) -> anyhow::Result<()> {
        log::info!("resume surface");
        let surface = self.instance.create_surface(window.clone())?;
        let surface_state = Self::create_surface_state(
            surface,
            &self.adapter,
            &self.device,
            &self.params,
            window.inner_size(),
        );
        window.request_redraw();
        self.surface_state = Some(surface_state);
        Ok(())
    }

    pub fn resize(&mut self, width: u32, height: u32) {
        log::info!("base resize {} x {}", width, height);
        let Some(surface_state) = &mut self.surface_state else {
            return;
        };
        if width > 0 && height > 0 {
            surface_state.config.width = width.min(self.params.max_texture_dimension_2d());
            surface_state.config.height = height.min(self.params.max_texture_dimension_2d());
            surface_state
                .surface
                .configure(&self.device, &surface_state.config);
        }
    }

    fn get_current_texture(&mut self) -> anyhow::Result<Option<wgpu::SurfaceTexture>> {
        let Some(surface_state) = &self.surface_state else {
            return Ok(None);
        };
        if surface_state.config.width == 0 || surface_state.config.height == 0 {
            return Ok(None);
        }
        // 画面に出力するsurfaceを取得
        let output = match surface_state.surface.get_current_texture() {
            wgpu::CurrentSurfaceTexture::Success(surface_texture) => surface_texture,
            wgpu::CurrentSurfaceTexture::Suboptimal(surface_texture) => surface_texture,
            wgpu::CurrentSurfaceTexture::Timeout
            | wgpu::CurrentSurfaceTexture::Occluded
            | wgpu::CurrentSurfaceTexture::Validation => {
                return Ok(None);
            }
            wgpu::CurrentSurfaceTexture::Outdated => {
                // SurfaceConfigの再構築
                surface_state
                    .surface
                    .configure(&self.device, &surface_state.config);
                return Ok(None);
            }
            wgpu::CurrentSurfaceTexture::Lost => {
                // 復帰可能なら復帰を試みる
                anyhow::bail!("Lost device");
            }
        };
        Ok(Some(output))
    }
}

#[derive(Debug)]
pub struct PipelineState {
    #[allow(dead_code)]
    uniform_buffer: wgpu::Buffer,
    uniform_bind_group: wgpu::BindGroup,
    buffer_render_pipeline: wgpu::RenderPipeline,
    vertex_buffer: wgpu::Buffer,
    vertex: Vec<Vertex>,
}

impl PipelineState {
    fn new(device: &wgpu::Device, format: TextureFormat) -> anyhow::Result<Self> {
        let uniform: VertexUniforms = VertexUniforms {
            screen_size: [800.0, 600.0],
            _padding: [0.0, 0.0],
        };
        let uniform_bind_group_layout =
            device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                entries: &[wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::VERTEX,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                }],
                label: Some("uniform_bind_group_layout"),
            });

        // uniformバッファ
        let uniform_buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("Uniform Buffer"),
            contents: bytemuck::cast_slice(&[uniform]),
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
        });

        // uniformバインドグループ
        let uniform_bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            layout: &uniform_bind_group_layout,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: uniform_buffer.as_entire_binding(),
            }],
            label: Some("uniform_bind_group"),
        });

        // パイプラインの作成
        let render_pipeline_layout =
            device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some("Render Pipeline Layout"),
                bind_group_layouts: &[Some(&uniform_bind_group_layout)],
                immediate_size: 0,
            });

        let shader_buffer = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("Dyn Shader"),
            source: wgpu::ShaderSource::Wgsl(include_str!("shader.wgsl").into()),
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
                    cull_mode: None,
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

        let vertex = vec![
            Vertex {
                position: [30.0, 30.0, 0.0],
                color: [1.0, 0.0, 0.0],
            },
            Vertex {
                position: [0.0, 60.0, 0.0],
                color: [0.0, 1.0, 0.0],
            },
            Vertex {
                position: [60.0, 60.0, 0.0],
                color: [0.0, 0.0, 1.0],
            },
            Vertex {
                position: [400.0, 200.0, 0.0],
                color: [1.0, 0.0, 0.0],
            },
            Vertex {
                position: [300.0, 500.0, 0.0],
                color: [0.0, 1.0, 0.0],
            },
            Vertex {
                position: [500.0, 500.0, 0.0],
                color: [0.0, 0.0, 1.0],
            },
            Vertex {
                position: [600.0, 300.0, 0.0],
                color: [0.6, 0.3, 0.0],
            },
            Vertex {
                position: [500.0, 450.0, 0.0],
                color: [0.6, 0.3, 0.0],
            },
            Vertex {
                position: [700.0, 450.0, 0.0],
                color: [0.6, 0.3, 0.0],
            },
        ];
        // 頂点バッファ
        let vertex_buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("Vertex Buffer"),
            contents: bytemuck::cast_slice(&vertex),
            usage: wgpu::BufferUsages::VERTEX,
        });

        Ok(Self {
            uniform_buffer,
            uniform_bind_group,
            buffer_render_pipeline,
            vertex_buffer,
            vertex,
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
            WindowEvent::Resized(size) => self.resize(size.width, size.height),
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

    pub fn resize(&mut self, width: u32, height: u32) {
        log::info!("resize builder {} x {}", width, height);
        let Some(base) = &mut self.base else {
            return;
        };
        base.resize(width, height);
    }

    fn render(&mut self) -> anyhow::Result<()> {
        let Some(base) = &mut self.base else {
            return Ok(());
        };
        let Some(output) = base.get_current_texture()? else {
            return Ok(());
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
    base: BaseState,
    pipeline: PipelineState,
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
        log::info!("resources resize {} x {}", width, height);
        self.base.resize(width, height);
    }

    fn handle_key(&mut self, event_loop: &ActiveEventLoop, key: KeyCode, pressed: bool) {
        match (key, pressed) {
            (KeyCode::Escape, true) => event_loop.exit(),
            _ => {}
        }
    }

    fn render(&mut self) -> anyhow::Result<()> {
        let Some(output) = self.base.get_current_texture()? else {
            return Ok(());
        };

        // アクセスするためのビューを作成
        let view = output
            .texture
            .create_view(&wgpu::TextureViewDescriptor::default());

        let base = &self.base;
        // 描画コマンドを記録するためのコマンドエンコーダを作成
        let mut encoder = base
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
                            r: 0.6,
                            g: 0.9,
                            b: 0.9,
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

            let pipeline = &self.pipeline;
            render_pass.set_pipeline(&pipeline.buffer_render_pipeline);
            render_pass.set_bind_group(0, &pipeline.uniform_bind_group, &[]);
            render_pass.set_vertex_buffer(0, pipeline.vertex_buffer.slice(..));
            render_pass.draw(0..pipeline.vertex.len() as u32, 0..1);
        }

        // コマンドを実行
        base.queue.submit(iter::once(encoder.finish()));
        // サーフェスに反映
        base.queue.present(output);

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
    // 将来複数回使う場合は Option をやめ take() の代わりに clone()して使う
    #[cfg(target_arch = "wasm32")]
    proxy: Option<winit::event_loop::EventLoopProxy<BaseState>>,
    state: State,
    focused: bool,
}

impl App {
    pub fn new(
        #[cfg(target_arch = "wasm32")] proxy: winit::event_loop::EventLoopProxy<BaseState>,
    ) -> Self {
        Self {
            #[cfg(target_arch = "wasm32")]
            proxy: Some(proxy),
            state: State::default(),
            focused: false,
        }
    }

    fn window_minimized(window: &Arc<Window>) -> bool {
        let size = window.inner_size();
        size.width == 0 || size.height == 0
    }

    fn create_window(event_loop: &ActiveEventLoop) -> Arc<Window> {
        #[cfg_attr(target_os = "android", allow(unused_mut))]
        let mut window_attributes = Window::default_attributes();

        #[cfg(all(not(target_arch = "wasm32"), not(target_os = "android")))]
        {
            window_attributes.inner_size = Some(winit::dpi::PhysicalSize::new(800, 600).into());
            window_attributes.visible = false;
        }

        #[cfg(target_arch = "wasm32")]
        {
            use wasm_bindgen::JsCast;
            use winit::platform::web::WindowAttributesExtWebSys;

            const CANVAS_ID: &str = "canvas";

            let window = wgpu::web_sys::window().unwrap_throw();
            let document = window.document().unwrap_throw();
            let canvas = document.get_element_by_id(CANVAS_ID).unwrap_throw();
            let html_canvas_element = canvas.unchecked_into();
            window_attributes = window_attributes.with_canvas(Some(html_canvas_element));
        }

        let window = Arc::new(event_loop.create_window(window_attributes).unwrap());

        #[cfg(all(not(target_arch = "wasm32"), not(target_os = "android")))]
        window.set_visible(true);

        window
    }
}

impl ApplicationHandler<BaseState> for App {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        // 復帰時は古いSurfaceが破棄されているためSurfaceのみ再作成する
        if let Some(resources) = &mut self.state.resources {
            if resources.base.surface_state.is_some() {
                return;
            }
            resources.base.resume_surface(&resources.window).unwrap();
            return;
        }

        // 初期化中サーフェスがなくなっていたら再作成して戻る
        if let Some(init) = &mut self.state.init {
            let Some(base) = &mut init.1.base else {
                return;
            };
            if base.surface_state.is_some() {
                return;
            }
            base.resume_surface(&init.1.window).unwrap();
            return;
        }

        let window = Self::create_window(event_loop);

        #[cfg(not(target_arch = "wasm32"))]
        {
            // ネイティブ / Android（初期対応）の場合はBase作成を同期で行っておく
            let mut builder = InitBuilder::new(window);
            builder.base = Some(pollster::block_on(BaseState::new(&builder.window)).unwrap());
            self.state.init = Some((InitStep::Base, builder));
        }

        #[cfg(target_arch = "wasm32")]
        {
            let builder = InitBuilder::new(window.clone());
            self.state.init = Some((InitStep::Base, builder));
            if let Some(proxy) = self.proxy.take() {
                wasm_bindgen_futures::spawn_local(async move {
                    assert!(
                        proxy
                            .send_event(
                                BaseState::new(&window)
                                    .await
                                    .expect("Unable to create canvas!!!")
                            )
                            .is_ok()
                    )
                });
            }
        }
    }

    fn suspended(&mut self, _event_loop: &ActiveEventLoop) {
        log::info!("app suspended");
        self.focused = false;
        if let Some(resources) = &mut self.state.resources {
            resources.base.suspend_surface();
            return;
        }

        let Some(init) = &mut self.state.init else {
            return;
        };
        // 初期化途中にバックグラウンドへ移行した場合
        if let Some(base) = &mut init.1.base {
            base.suspend_surface();
        }
    }

    fn user_event(&mut self, _event_loop: &ActiveEventLoop, event: BaseState) {
        // BaseStateを設定する
        let Some(init) = &mut self.state.init else {
            return;
        };
        let size = init.1.window.inner_size();
        log::info!("size = {:?}", size);
        init.1.base = Some(event);
        // ここで0ならリサイズイベントが飛んでくるのでそこで行われる
        init.1.resize(size.width, size.height);
        init.1.window.request_redraw();
    }

    fn about_to_wait(&mut self, _event_loop: &ActiveEventLoop) {
        if let Some(resources) = &self.state.resources {
            if self.focused {
                if resources.base.surface_state.is_some()
                    && !Self::window_minimized(&resources.window)
                {
                    resources.window.request_redraw();
                }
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
                let Some(surface_state) = &base.surface_state else {
                    return;
                };
                let pipeline =
                    PipelineState::new(&base.device, surface_state.config.format).unwrap();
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
                    base,
                    pipeline,
                };

                if resources.base.surface_state.is_some() {
                    resources.window.request_redraw();
                }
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
            WindowEvent::Resized(size) => {
                log::info!("app resize {:?}", size);
            }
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

#[cfg(not(target_os = "android"))]
pub fn run() -> anyhow::Result<()> {
    #[cfg(not(target_arch = "wasm32"))]
    {
        env_logger::Builder::from_env(env_logger::Env::default().default_filter_or("info")).init();
    }
    #[cfg(target_arch = "wasm32")]
    {
        console_log::init_with_level(log::Level::Info).unwrap_throw();
    }

    let event_loop = EventLoop::with_user_event().build()?;

    #[cfg(not(target_arch = "wasm32"))]
    {
        let mut app = App::new();
        event_loop.run_app(&mut app)?;
    }
    #[cfg(target_arch = "wasm32")]
    {
        use winit::platform::web::EventLoopExtWebSys;

        let proxy = event_loop.create_proxy();
        let app = App::new(proxy);
        event_loop.spawn_app(app);
    }

    Ok(())
}

#[cfg(target_os = "android")]
#[unsafe(no_mangle)]
fn android_main(android_app: winit::platform::android::activity::AndroidApp) {
    use winit::platform::android::EventLoopBuilderExtAndroid;

    android_logger::init_once(
        android_logger::Config::default()
            .with_max_level(log::LevelFilter::Info)
            .with_tag("sample03_multi_platform"),
    );

    let event_loop = EventLoop::with_user_event()
        .with_android_app(android_app)
        .build()
        .expect("Failed to build Android event loop");

    let mut app = App::new();
    event_loop
        .run_app(&mut app)
        .expect("Android event loop failed");
}

#[cfg(target_arch = "wasm32")]
#[wasm_bindgen(start)]
pub fn run_web() -> Result<(), wasm_bindgen::JsValue> {
    console_error_panic_hook::set_once();
    run().unwrap_throw();

    Ok(())
}
