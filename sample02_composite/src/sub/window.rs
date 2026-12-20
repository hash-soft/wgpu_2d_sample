use std::ops;

use crate::sub::{
    frame_renderer::FrameRenderer,
    item_renderer::{ItemPipelineBatch, ItemRenderer, TextPaint},
};

#[derive(Debug, Default, PartialEq, Clone, Copy)]
pub enum CursorType {
    #[default]
    None,
    Select,
    Pause,
}

/// frameとtextのrendererを使ってウィンドウを作る
#[derive(Debug, Default)]
pub struct Window {
    item_id: u32,
    position: (f32, f32),
    size: (f32, f32),
    count: u32,
    cursor: CursorType,
    cursor_index: u32,
    active: bool,
}

impl Window {
    pub fn item_id(&self) -> u32 {
        self.item_id
    }

    fn to_inner_position(&self, offset: (f32, f32)) -> (f32, f32) {
        (
            self.position.0 + offset.0 + 8.0,
            self.position.1 + offset.1 + 8.0,
        )
    }
}

#[derive(Debug)]
pub struct IconPaint {
    pub size: [f32; 2],
    pub uv_size: [f32; 2],
    pub enable: bool,
}

#[repr(C)]
#[derive(Copy, Clone, Debug, Default, bytemuck::Pod, bytemuck::Zeroable)]
pub struct ItemInstance {
    pub position: [f32; 2],  // 表示ピクセル位置
    pub size: [f32; 2],      // 表示ピクセルサイズ
    pub uv_offset: [f32; 2], // 切り出しUVオフセット
    pub uv_size: [f32; 2],   // 切り出しUVサイズ
    pub texture_index: u32,
    pub opacity: f32, // 透過度
    pub z: f32,
    pub color_multiply: [f32; 4],
    pub color_add: [f32; 4],
}

impl ItemInstance {
    fn desc() -> wgpu::VertexBufferLayout<'static> {
        wgpu::VertexBufferLayout {
            array_stride: std::mem::size_of::<ItemInstance>() as wgpu::BufferAddress,
            step_mode: wgpu::VertexStepMode::Instance,
            attributes: &[
                // location(0): position
                wgpu::VertexAttribute {
                    offset: 0,
                    shader_location: 0,
                    format: wgpu::VertexFormat::Float32x2,
                },
                // location(1): size
                wgpu::VertexAttribute {
                    offset: std::mem::size_of::<[f32; 2]>() as wgpu::BufferAddress,
                    shader_location: 1,
                    format: wgpu::VertexFormat::Float32x2,
                },
                // location(2): uv_offset
                wgpu::VertexAttribute {
                    offset: std::mem::size_of::<[f32; 4]>() as wgpu::BufferAddress,
                    shader_location: 2,
                    format: wgpu::VertexFormat::Float32x2,
                },
                // location(3): uv_size
                wgpu::VertexAttribute {
                    offset: std::mem::size_of::<[f32; 6]>() as wgpu::BufferAddress,
                    shader_location: 3,
                    format: wgpu::VertexFormat::Float32x2,
                },
                // location(4): texture_index
                wgpu::VertexAttribute {
                    offset: std::mem::size_of::<[f32; 8]>() as wgpu::BufferAddress,
                    shader_location: 4,
                    format: wgpu::VertexFormat::Uint32,
                },
                // location(5): opacity
                wgpu::VertexAttribute {
                    offset: std::mem::size_of::<[f32; 9]>() as wgpu::BufferAddress,
                    shader_location: 5,
                    format: wgpu::VertexFormat::Float32,
                },
                // location(6): z
                wgpu::VertexAttribute {
                    offset: std::mem::size_of::<[f32; 10]>() as wgpu::BufferAddress,
                    shader_location: 6,
                    format: wgpu::VertexFormat::Float32,
                },
                // location(7): color_multiply
                wgpu::VertexAttribute {
                    offset: std::mem::size_of::<[f32; 11]>() as wgpu::BufferAddress,
                    shader_location: 7,
                    format: wgpu::VertexFormat::Float32x4,
                },
                // location(8): color_add
                wgpu::VertexAttribute {
                    offset: std::mem::size_of::<[f32; 15]>() as wgpu::BufferAddress,
                    shader_location: 8,
                    format: wgpu::VertexFormat::Float32x4,
                },
            ],
        }
    }
}

#[derive(Debug, Default)]
struct ItemTextureRegion {
    #[allow(dead_code)]
    width: u16,
    #[allow(dead_code)]
    height: u16,
    item_width: f32,
    item_height: f32,
    uv_offset: [f32; 2],
    uv_size: [f32; 2],
}

#[derive(Debug)]
pub struct ItemBounds {
    left: f32,
    top: f32,
    right: f32,
    bottom: f32,
}

impl ItemBounds {
    pub fn new(left: f32, top: f32, right: f32, bottom: f32) -> Self {
        ItemBounds {
            left,
            top,
            right,
            bottom,
        }
    }

    fn to_inner(&self, window: &Window) -> Self {
        ItemBounds::new(
            window.position.0 + 8.0 + self.left(),
            window.position.1 + 8.0 + self.top(),
            window.position.0 + 8.0 + self.right(),
            window.position.1 + 8.0 + self.bottom(),
        )
    }

    pub fn left(&self) -> f32 {
        self.left
    }
    pub fn top(&self) -> f32 {
        self.top
    }
    pub fn right(&self) -> f32 {
        self.right
    }
    pub fn bottom(&self) -> f32 {
        self.bottom
    }
}

const MAX_ITEM: usize = 100;

// グループは外で管理する
pub struct WindowManager {
    windows: Vec<Window>,
    max: u32,
    item_pipeline: ItemPipelineBatch,
    items: Vec<ItemInstance>,
    item_regions: Vec<ItemTextureRegion>,
    max_item: u32,
    frame_ranges: Vec<ops::Range<u32>>, // 前面から描画するので後ろから格納していく
    item_ranges: Vec<ops::Range<u32>>,  // フレームと違い描画順序は自由なので先頭から格納していく
}

/// update以外インスタンスは更新しないので別で呼ぶ必要がある
/// できればupdateの時も埋め込まず別で呼びたい
/// todo: 実際に使うとなるとインスタンス関係はviewになるから分離が必要か？
impl WindowManager {
    pub fn new(device: &wgpu::Device, item_renderer: &ItemRenderer) -> Self {
        let item_shader_buffer = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("Item Shader"),
            source: wgpu::ShaderSource::Wgsl(include_str!("../shader_item.wgsl").into()),
        });
        let item_pipeline = item_renderer.create_pipeline(
            &item_shader_buffer,
            Some(wgpu::CompareFunction::Greater),
            std::mem::size_of::<ItemInstance>() * MAX_ITEM,
            ItemInstance::desc(),
        );
        Self {
            windows: vec![],
            max: 50,
            item_pipeline,
            items: Vec::new(),
            item_regions: Vec::new(),
            max_item: MAX_ITEM as u32,
            frame_ranges: vec![],
            item_ranges: vec![],
        }
    }

    pub fn inner_size(size: &(f32, f32)) -> (f32, f32) {
        (size.0 - 16.0, size.1 - 16.0)
    }

    pub fn item_id(&self, index: u32) -> Option<u32> {
        if let Some(window) = self.windows.get(index as usize) {
            Some(window.item_id)
        } else {
            None
        }
    }

    pub fn windows(&self) -> &Vec<Window> {
        &self.windows
    }

    pub fn items(&self) -> &Vec<ItemInstance> {
        &self.items
    }

    pub fn frame_ranges(&self) -> &Vec<ops::Range<u32>> {
        &self.frame_ranges
    }

    pub fn item_ranges(&self) -> &Vec<ops::Range<u32>> {
        &self.item_ranges
    }

    pub fn get_item_size(&self, index: usize) -> Option<(f32, f32)> {
        let Some(region) = self.item_regions.get(index) else {
            return None;
        };
        Some((region.item_width, region.item_height))
    }

    pub fn window_cursor(&mut self, index: u32) -> Option<CursorType> {
        if let Some(window) = self.windows.get(index as usize) {
            Some(window.cursor)
        } else {
            None
        }
    }

    pub fn create_window(
        &mut self,
        item_id: u32,
        position: (f32, f32),
        size: (f32, f32),
        active: bool,
        frame_renderer: &FrameRenderer,
    ) -> Option<u32> {
        if self.windows.len() >= self.max as usize {
            return None;
        }
        let index = self.windows.len() as u32;
        self.windows.push(Window {
            item_id,
            position,
            size,
            active,
            ..Default::default()
        });
        // ここでrangeを作っておく
        let frame_end = frame_renderer.remain_frames_count() as u32;
        self.frame_ranges.push(frame_end..frame_end);
        let item_start = self.items.len() as u32;
        self.item_ranges.push(item_start..item_start);

        Some(index)
    }

    /// サイズ変更でitemを消すので範囲を作り直すためのもの
    pub fn repaire_window(&mut self) {
        let start = self.items.len() as u32;
        self.item_ranges.push(start..start);
    }

    pub fn pop_window(&mut self, frame_renderer: &mut FrameRenderer) -> Option<Window> {
        // 必要になったときのために一応
        let window = self.windows.pop();
        if window.is_none() {
            return None;
        }

        if let Some(pop) = self.frame_ranges.pop() {
            frame_renderer.back_remain_frames_count(pop.len());
        }
        if let Some(pop) = self.item_ranges.pop() {
            println!("pop item range: {:?}", pop);
            let count = pop.len();
            if count > self.items.len() {
                self.items.clear();
            } else {
                self.items.truncate(self.items.len() - count);
            }
            if count > self.item_regions.len() {
                self.item_regions.clear();
            } else {
                self.item_regions.truncate(self.item_regions.len() - count);
            }
        }

        window
    }

    pub fn update(&mut self, item_renderer: &mut ItemRenderer) {
        for i in 0..self.windows.len() {
            let window = &mut self.windows[i];
            if !window.active {
                continue;
            }
            let max_count = match window.cursor {
                CursorType::Select => 32,
                CursorType::Pause => 64,
                _ => {
                    continue;
                }
            };
            window.count = (window.count + 1) % max_count;
            let count = window.count;
            let cursor = window.cursor_index;
            let range = cursor as usize..(cursor + 1) as usize;
            let change = match window.cursor {
                CursorType::Select => {
                    let opacity = Self::count_to_opacity(count);
                    self.set_item_opacity(range.clone(), opacity)
                }
                CursorType::Pause => self.move_item_pause(range.clone(), count),
                _ => {
                    continue;
                }
            };

            if change {
                self.write_item_buffer(item_renderer, range);
            }
        }
    }

    fn set_item_opacity(&mut self, range: ops::Range<usize>, opacity: f32) -> bool {
        let mut change = false;
        let slice = &mut self.items[range];
        for instance in slice.iter_mut() {
            if instance.opacity != opacity {
                instance.opacity = opacity;
                change = true;
            }
        }
        change
    }

    fn move_item_pause(&mut self, range: ops::Range<usize>, count: u32) -> bool {
        let mut change = false;
        let x = (count / 16 % 2) as f32;
        let y = (count / 32 % 2) as f32;
        let uv_offset = [(144.0 + x * 24.0) / 192.0, (96.0 + y * 24.0) / 192.0];
        let slice = &mut self.items[range];
        for instance in slice.iter_mut() {
            if instance.uv_offset != uv_offset {
                instance.uv_offset = uv_offset;
                change = true;
            }
        }
        change
    }

    pub fn change_active(&mut self, index: usize, active: bool, instance_update: bool) {
        if let Some(window) = self.windows.get_mut(index) {
            window.count = 0;
            window.active = active;
            let cursor = window.cursor_index;
            if instance_update {
                let opacity = Self::count_to_opacity(window.count);
                let range = cursor as usize..(cursor + 1) as usize;
                self.set_item_opacity(range.clone(), opacity);
            }
        }
    }

    fn count_to_opacity(count: u32) -> f32 {
        if count < 20 { 1.0 } else { 0.0 }
    }

    pub fn clear_item(&mut self) {
        self.items.clear();
        self.item_regions.clear();
        self.item_ranges.clear();
    }

    pub fn end_build_frame(&mut self, frame_renderer: &FrameRenderer) {
        if let Some(last) = self.frame_ranges.last_mut() {
            // rangeは追加しておく
            // zバッファ埋めが必要なので0ということはないが
            let start = frame_renderer.remain_frames_count() as u32;
            last.start = start;
        }
    }

    pub fn set_frame_color(
        &mut self,
        frame_renderer: &mut FrameRenderer,
        range: &ops::Range<u32>,
        enable: bool,
    ) {
        let start = range.start as usize;
        let end = range.end as usize;
        frame_renderer.set_color(start..end, enable);
    }

    pub fn build_frame(&self, frame_renderer: &mut FrameRenderer, index: u32) {
        let window = if let Some(window) = self.windows.get(index as usize) {
            window
        } else {
            return;
        };
        // zの分子 テキストの分もあるので2倍かつ0.0より大きくないといけないので+1
        let n_num = (index + 1) as f32 * 2.0 - 1.0;
        frame_renderer.push_window(&window.position, &window.size, n_num / 256.0, 1);
    }

    pub fn end_build_item(&mut self) {
        if let Some(last) = self.item_ranges.last_mut() {
            // なにも描画しない場合もあるのでstartとendが同じでも追加する必要がある
            last.end = self.items.len() as u32;
        }
    }

    /// Noneの場合でも入れる
    pub fn save_cursor_point(&mut self, index: u32, cursor: CursorType) {
        if let Some(window) = self.windows.get_mut(index as usize) {
            window.cursor = cursor;
            window.cursor_index = self.items.len() as u32;
        }
    }

    pub fn remove_last_cursor(&mut self) {
        if let Some(window) = self.windows.last_mut() {
            window.cursor = CursorType::None;
            window.cursor_index = 0;
        }
    }

    pub fn write_item_buffer(&self, item_renderer: &ItemRenderer, range: ops::Range<usize>) {
        if range.is_empty() {
            return;
        }
        let start = range.start;
        let slice = &self.items[range];
        item_renderer.queue().write_buffer(
            &self.item_pipeline.item_instance_buffer(),
            (std::mem::size_of::<ItemInstance>() * start) as wgpu::BufferAddress,
            bytemuck::cast_slice(slice),
        );
    }

    pub fn render_item(
        &self,
        item_renderer: &ItemRenderer,
        render_pass: &mut wgpu::RenderPass<'_>,
    ) {
        item_renderer.render(render_pass, &self.item_pipeline, 0..self.items.len() as u32);
    }

    pub fn set_item_color(&mut self, range: &ops::Range<u32>, enable: bool) {
        let start = range.start as usize;
        let end = range.end as usize;
        let color = if enable {
            [1.0, 1.0, 1.0, 1.0]
        } else {
            [0.5, 0.5, 0.5, 1.0]
        };
        let slice = &mut self.items[start..end];
        for instance in slice.iter_mut() {
            instance.color_multiply = color;
        }
    }

    pub fn build_icon(
        &mut self,
        index: u32,
        x: f32,
        y: f32,
        uv_offset: &[f32; 2],
        paint: &IconPaint,
    ) {
        let Some(window) = self.windows.get(index as usize) else {
            return;
        };
        if self.is_item_limit() {
            return;
        }
        let (left, top) = window.to_inner_position((x, y));
        let z = (index + 1) as f32 * 2.0 / 256.0;

        let instance = ItemInstance {
            position: [left, top],
            size: paint.size,
            uv_offset: *uv_offset,
            uv_size: paint.uv_size,
            texture_index: 0, // 0固定
            opacity: 1.0,
            z,
            color_multiply: if paint.enable {
                [1.0, 1.0, 1.0, 1.0]
            } else {
                [0.5, 0.5, 0.5, 1.0]
            },
            color_add: [0.0, 0.0, 0.0, 0.0],
        };

        let region: ItemTextureRegion = ItemTextureRegion {
            width: paint.size[0] as u16,
            height: paint.size[1] as u16,
            item_width: paint.size[0],
            item_height: paint.size[1],
            uv_offset: instance.uv_offset,
            uv_size: paint.uv_size,
        };

        self.items.push(instance);
        self.item_regions.push(region);
    }

    /// glyphを取得するところ以外はdrawと同じなので共通化したい
    pub fn build_system_item(
        &mut self,
        item_renderer: &mut ItemRenderer,
        index: u32,
        x: f32,
        y: f32,
        item_idex: u32,
        paint: &TextPaint,
        bounds: Option<&ItemBounds>,
    ) {
        let Some(window) = self.windows.get(index as usize) else {
            return;
        };
        if self.is_item_limit() {
            return;
        }

        let glyph = item_renderer.get_system_item(item_idex);
        let Some(glyph) = glyph else {
            return;
        };

        let (left, top) = window.to_inner_position((x, y));
        let z = (index + 1) as f32 * 2.0 / 256.0;
        let pad = paint.line_width as f32 / 2.0;
        let pos_x = left - pad;
        let pos_y = top - pad;

        let width = glyph.atlas_width() as f32;
        let height = glyph.atlas_height() as f32;
        // 元の表示矩形（スクリーン座標）
        let size_w = width;
        let size_h = height;
        let uv_offset = glyph.uv_offset();
        let uv_size = glyph.uv_size();

        let mut instance = ItemInstance {
            position: [pos_x, pos_y],
            size: [size_w, size_h],
            uv_offset,
            uv_size,
            texture_index: glyph.atlas_index() + 1,
            opacity: 1.0,
            z,
            color_multiply: if paint.enable {
                [1.0, 1.0, 1.0, 1.0]
            } else {
                [0.5, 0.5, 0.5, 1.0]
            },
            color_add: [0.0, 0.0, 0.0, 0.0],
        };

        let region = ItemTextureRegion {
            width: glyph.atlas_width(),
            height: glyph.atlas_height(),
            item_width: glyph.item_width(),
            item_height: glyph.item_height(),
            uv_offset: glyph.uv_offset(),
            uv_size: glyph.uv_size(),
        };

        if let Some(b) = bounds {
            let screen_bounds = b.to_inner(window);
            Self::clipping_item(
                &mut instance,
                left,
                top,
                paint.line_width,
                &region,
                &screen_bounds,
            );
        };

        self.items.push(instance);
        self.item_regions.push(region);
    }

    pub fn build_text(
        &mut self,
        text_renderer: &mut ItemRenderer,
        index: u32,
        x: f32,
        y: f32,
        text: &str,
        paint: &TextPaint,
        bounds: Option<&ItemBounds>,
    ) {
        let Some(window) = self.windows.get(index as usize) else {
            return;
        };
        if self.is_item_limit() {
            return;
        }

        let (left, top) = window.to_inner_position((x, y));
        let z = (index + 1) as f32 * 2.0 / 256.0;
        let pad = paint.line_width as f32 / 2.0;
        let pos_x = left - pad;
        let pos_y = top - pad;

        if text.is_empty() {
            // 空インスタンスを作成する
            let instance = ItemInstance {
                position: [pos_x, pos_y],
                texture_index: 1, // 1番目固定
                opacity: 1.0,
                z,
                color_multiply: if paint.enable {
                    [1.0, 1.0, 1.0, 1.0]
                } else {
                    [0.5, 0.5, 0.5, 1.0]
                },
                color_add: [0.0, 0.0, 0.0, 0.0],
                ..ItemInstance::default()
            };
            self.items.push(instance);
            self.item_regions.push(ItemTextureRegion::default());
            return;
        }

        let glyph = text_renderer.draw_text(text, &paint);
        let Some(glyph) = glyph else {
            return;
        };

        let width = glyph.atlas_width() as f32;
        let height = glyph.atlas_height() as f32;
        // 元の表示矩形（スクリーン座標）
        let size_w = width;
        let size_h = height;
        let uv_offset = glyph.uv_offset();
        let uv_size = glyph.uv_size();

        let mut instance = ItemInstance {
            position: [pos_x, pos_y],
            size: [size_w, size_h],
            uv_offset,
            uv_size,
            texture_index: glyph.atlas_index() + 1,
            opacity: 1.0,
            z,
            color_multiply: if paint.enable {
                [1.0, 1.0, 1.0, 1.0]
            } else {
                [0.5, 0.5, 0.5, 1.0]
            },
            color_add: [0.0, 0.0, 0.0, 0.0],
        };

        let region = ItemTextureRegion {
            width: glyph.atlas_width(),
            height: glyph.atlas_height(),
            item_width: glyph.item_width(),
            item_height: glyph.item_height(),
            uv_offset: glyph.uv_offset(),
            uv_size: glyph.uv_size(),
        };

        if let Some(b) = bounds {
            let screen_bounds = b.to_inner(window);
            Self::clipping_item(
                &mut instance,
                left,
                top,
                paint.line_width,
                &region,
                &screen_bounds,
            );
        };

        self.items.push(instance);
        self.item_regions.push(region);
    }

    /// instanceを動かしているだけで item_renderer に関与はしない
    /// item_regions に座標を保持しているから可能
    /// 別の表示に変える場合は rebuild 的なことをする必要がある
    pub fn build_clipping_text(
        &mut self,
        index: u32,
        item_index: u32,
        x: f32,
        y: f32,
        line_width: u8,
        bounds: &ItemBounds,
    ) {
        let Some(window) = self.windows.get(index as usize) else {
            return;
        };
        let Some(instance) = self.items.get_mut(item_index as usize) else {
            return;
        };
        let Some(region) = self.item_regions.get(item_index as usize) else {
            return;
        };
        let (left, top) = window.to_inner_position((x, y));
        let screen_bounds = bounds.to_inner(window);
        Self::clipping_item(instance, left, top, line_width, region, &screen_bounds);
    }

    /// 切り詰めた後のサイズを返す
    pub fn truncate_item(&mut self, index: u32, len: u32) -> Option<u32> {
        let Some(range) = self.item_ranges.get_mut(index as usize) else {
            return None;
        };
        // 切り詰めるサイズより大きければ何もしない
        if len as usize > range.len() {
            return Some(range.len() as u32);
        }
        range.end = range.start + len;
        self.items.truncate(range.end as usize);
        self.item_regions.truncate(range.end as usize);
        Some(range.len() as u32)
    }

    pub fn remove_item(&mut self, index: u32, pos: u32) -> Option<u32> {
        let Some(range) = self.item_ranges.get_mut(index as usize) else {
            return None;
        };
        // 位置が範囲外ならなにもしない
        if !range.contains(&pos) {
            return None;
        }
        // これ以降のrangeのstartとendを-1する必要がある
        range.end = range.end - 1;
        self.items.remove(pos as usize);
        self.item_regions.remove(pos as usize);
        Some(range.len() as u32)
    }

    fn clipping_item(
        instance: &mut ItemInstance,
        x: f32,
        y: f32,
        line_width: u8,
        region: &ItemTextureRegion,
        bounds: &ItemBounds,
    ) {
        let pad = line_width as f32 / 2.0;
        let pos_x = x - pad;
        let pos_y = y - pad;
        let size_w = region.item_width;
        let size_h = region.item_height;
        let mut uv_offset = region.uv_offset;
        let mut uv_size = region.uv_size;

        let orig_right = pos_x + size_w;
        let orig_bottom = pos_y + size_h;
        // 交差領域（クリッピング後の矩形）を計算
        let clipped_left = pos_x.max(bounds.left());
        let clipped_top = pos_y.max(bounds.top());
        let clipped_right = orig_right.min(bounds.right());
        let clipped_bottom = orig_bottom.min(bounds.bottom());
        // bounds の完全に外側にある場合
        if clipped_left >= clipped_right || clipped_top >= clipped_bottom {
            // サイズを0にする
            instance.size = [0.0, 0.0];
            instance.uv_offset = [0.0, 0.0];
            instance.uv_size = [0.0, 0.0];
            return;
        }
        let new_w = clipped_right - clipped_left;
        let new_h = clipped_bottom - clipped_top;
        // 切り取られたピクセル量から UV オフセットと UV サイズを再計算
        let crop_left = clipped_left - pos_x;
        let crop_top = clipped_top - pos_y;
        if size_w > 0.0 {
            let u_ratio = crop_left / size_w;
            let uw_ratio = new_w / size_w;
            uv_offset[0] += uv_size[0] * u_ratio;
            uv_size[0] *= uw_ratio;
        }
        if size_h > 0.0 {
            let v_ratio = crop_top / size_h;
            let vh_ratio = new_h / size_h;
            uv_offset[1] += uv_size[1] * v_ratio;
            uv_size[1] *= vh_ratio;
        }

        instance.position = [clipped_left, clipped_top];
        instance.size = [new_w, new_h];
        instance.uv_offset = uv_offset;
        instance.uv_size = uv_size;
    }

    fn is_item_limit(&self) -> bool {
        self.items.len() > self.max_item as usize
    }
}
