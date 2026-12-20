use std::collections::VecDeque;

#[derive(Debug)]
pub struct DataWindow {
    pub position: (f32, f32),
    pub size: (f32, f32),
    pub texts: Vec<String>,
    pub font_size: u16,
    pub height: u16,
}

pub struct SystemItem {
    pub text: String,
    pub size: u16,
}

pub struct Rom {
    pub windows: Vec<DataWindow>,
    pub system_items: Vec<SystemItem>,
    pub texts: Vec<String>,
}

impl Rom {
    pub fn new() -> Self {
        Self {
            windows: vec![
                DataWindow {
                    position: (120.0, 20.0),
                    size: (36.0 * 6.0, 200.0),
                    texts: vec![
                        "じゅもん".to_string(),
                        "どうぐ".to_string(),
                        "つよさ".to_string(),
                        "さくせん".to_string(),
                    ],
                    font_size: 36,
                    height: 40,
                },
                DataWindow {
                    position: (228.0, 20.0),
                    size: (36.0 * 7.0, 350.0),
                    texts: vec![
                        "ウィト".to_string(),
                        "ウイデア".to_string(),
                        "トレパー".to_string(),
                        "スキリト".to_string(),
                        "ブレスア".to_string(),
                        "タスパオ".to_string(),
                        "ラトクス".to_string(),
                        "じゅもん".to_string(),
                    ],
                    font_size: 36,
                    height: 40,
                },
                DataWindow {
                    position: (120.0, 340.0),
                    size: (720.0, 180.0),
                    texts: Vec::new(),
                    font_size: 36,
                    height: 48,
                },
            ],
            system_items: vec![
                SystemItem {
                    text: "０".to_string(),
                    size: 36,
                },
                SystemItem {
                    text: "１".to_string(),
                    size: 36,
                },
                SystemItem {
                    text: "２".to_string(),
                    size: 36,
                },
                SystemItem {
                    text: "３".to_string(),
                    size: 36,
                },
                SystemItem {
                    text: "４".to_string(),
                    size: 36,
                },
                SystemItem {
                    text: "５".to_string(),
                    size: 36,
                },
                SystemItem {
                    text: "６".to_string(),
                    size: 36,
                },
                SystemItem {
                    text: "７".to_string(),
                    size: 36,
                },
                SystemItem {
                    text: "８".to_string(),
                    size: 36,
                },
                SystemItem {
                    text: "９".to_string(),
                    size: 36,
                },
                SystemItem {
                    text: "".to_string(),
                    size: 0,
                },
            ],
            texts: vec![
                "システムは　じゅもんを\n唱えようとした！！\nしかし　まだ　実装されていない！！"
                    .to_string(),
                "仕方ないので　あきらめた！！".to_string(),
            ],
        }
    }
}

#[derive(Copy, Clone, PartialEq, Eq, Debug)]
pub enum Scene {
    Map,
    Menu,
}

pub struct Ram {
    scene: Scene,
    pub next_scene: Option<Scene>,
    pub start_menu_index: Option<u32>,
    pub messaging: bool,
    pub message_index: u32,
    pub message_row: u32,
    pub message_state_ends: Vec<f32>,
    pub disp_texts: Vec<String>,
    pub next_texts: VecDeque<String>,
    pub line_len: u32,
    pub ref_text_index: Option<u32>,
    pub scroll_count: u32,
    pub scroll_height: u32,
}

impl Ram {
    pub fn new() -> Self {
        Self {
            scene: Scene::Map,
            next_scene: None,
            start_menu_index: None,
            messaging: false,
            message_index: 0,
            message_row: 0,
            message_state_ends: Vec::new(),
            disp_texts: Vec::new(),
            next_texts: VecDeque::new(),
            line_len: 0,
            ref_text_index: None,
            scroll_count: 0,
            scroll_height: 0,
        }
    }

    pub fn scene(&self) -> Scene {
        self.scene
    }

    pub fn apply_next_scene(&mut self) {
        if let Some(scene) = self.next_scene {
            self.scene = scene;
            self.next_scene = None;
        }
    }
}
