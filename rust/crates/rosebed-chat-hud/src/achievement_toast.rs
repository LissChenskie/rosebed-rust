//! Port of `src/render/achievement_toast.zig`.
//!
//! The sliding achievement toast in the top-right corner: either a "taken"
//! banner with the achievement title, or a hint with the wrapped description.
//! `text_wrap` is the real `rosebed-render-gl` port, `MeshBuilder` is the real
//! `rosebed-render-core` port and the GL bindings are the real `rosebed-gl`
//! crate; `gui`, `Font` and `achievements` are the real `rosebed-gui`,
//! `rosebed-font` and `rosebed-achievements` ports.

use rosebed_gl::Gl;
use rosebed_render_core::mesh_builder::MeshBuilder;
use rosebed_render_gl::text_wrap;

use crate::game_shim::achievements;
use crate::gui_shim::{self as gui, Ui};

pub const WINDOW_WIDTH: f32 = 160.0;
pub const WINDOW_HEIGHT: f32 = 32.0;
pub const WINDOW_U: f32 = 96.0;
pub const WINDOW_V: f32 = 202.0;
pub const TEXTURE_SIZE: f32 = 256.0;

pub const SHOW_MILLIS: f64 = 3000.0;
pub const HINT_HEAD_START: f64 = 2500.0;
pub const DROP_HEIGHT: f64 = 36.0;
pub const DESCRIPTION_WIDTH: u32 = 120;

const TEXT_X: f32 = 30.0;
const FIRST_LINE_Y: f32 = 7.0;
const SECOND_LINE_Y: f32 = 18.0;
const ICON_X: f32 = 8.0;
const ICON_Y: f32 = 8.0;

const BANNER_COLOR: [u8; 4] = [255, 255, 0, 255];
const TITLE_COLOR: [u8; 4] = [255, 255, 255, 255];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Taken,
    Hint,
}

/// `achievement_toast.State`: the toast being shown, if any.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct State {
    pub shown: Option<achievements::Id>,
    pub kind: Kind,
    pub started_ms: f64,
}

impl Default for State {
    fn default() -> Self {
        State {
            shown: None,
            kind: Kind::Taken,
            started_ms: 0.0,
        }
    }
}

impl State {
    pub fn announce(&mut self, id: achievements::Id, now_ms: f64) {
        self.shown = Some(id);
        self.kind = Kind::Taken;
        self.started_ms = now_ms;
    }

    pub fn hint(&mut self, id: achievements::Id, now_ms: f64) {
        self.shown = Some(id);
        self.kind = Kind::Hint;
        self.started_ms = now_ms - HINT_HEAD_START;
    }

    pub fn progress(&self, now_ms: f64) -> f64 {
        (now_ms - self.started_ms) / SHOW_MILLIS
    }

    pub fn visible(&self, now_ms: f64) -> bool {
        if self.shown.is_none() {
            return false;
        }
        if self.kind == Kind::Hint {
            return true;
        }
        let at = self.progress(now_ms);
        at >= 0.0 && at <= 1.0
    }
}

/// `achievement_toast.slideOffset`: the eased drop-in/out offset of the toast.
pub fn slide_offset(at: f64) -> f64 {
    let mut eased = at * 2.0;
    if eased > 1.0 {
        eased = 2.0 - eased;
    }
    eased *= 4.0;
    eased = 1.0 - eased;
    if eased < 0.0 {
        eased = 0.0;
    }
    eased *= eased;
    eased *= eased;
    -(eased * DROP_HEIGHT)
}

/// `achievement_toast.draw`: the toast window, its text and the achievement
/// icon.
pub fn draw(gl: &mut dyn Gl, ui: Ui, state: State, now_ms: f64, inventory_key: &str) {
    let Some(id) = state.shown else {
        return;
    };
    if !state.visible(now_ms) {
        return;
    }

    let entry = id.def();
    let x = ui.res.width - WINDOW_WIDTH;
    let y: f32 = slide_offset(state.progress(now_ms)) as f32;

    gui::begin_overlay(gl);

    let mut window = MeshBuilder::default();
    gui::append_rect(
        &mut window,
        x,
        y,
        WINDOW_WIDTH,
        WINDOW_HEIGHT,
        gui::pixel_uv(
            WINDOW_U,
            WINDOW_V,
            WINDOW_WIDTH,
            WINDOW_HEIGHT,
            TEXTURE_SIZE,
            TEXTURE_SIZE,
        ),
        ui.res,
    );
    gui::draw_textured_mesh(gl, &window, &ui.shader, &ui.textures.achievement);

    let mut text = MeshBuilder::default();
    match state.kind {
        Kind::Hint => {
            let mut buffer = [0u8; text_wrap::BUFFER_BYTES];
            let described = achievements::describe(&mut buffer, id, inventory_key);
            let wrapped = text_wrap::wrap(&ui.font, described.as_bytes(), DESCRIPTION_WIDTH);
            for index in 0..wrapped.count {
                let line_y = y + FIRST_LINE_Y + index as f32 * text_wrap::LINE_HEIGHT;
                gui::append_text_color(
                    &mut text,
                    &ui.font,
                    wrapped.line(index),
                    x + TEXT_X,
                    line_y,
                    TITLE_COLOR,
                    ui.res,
                );
            }
        }
        Kind::Taken => {
            gui::append_text_color(
                &mut text,
                &ui.font,
                achievements::GET_BANNER.as_bytes(),
                x + TEXT_X,
                y + FIRST_LINE_Y,
                BANNER_COLOR,
                ui.res,
            );
            gui::append_text_color(
                &mut text,
                &ui.font,
                entry.title.as_bytes(),
                x + TEXT_X,
                y + SECOND_LINE_Y,
                TITLE_COLOR,
                ui.res,
            );
        }
    }
    gui::draw_textured_mesh(gl, &text, &ui.shader, &ui.font);

    let mut blocks = MeshBuilder::default();
    let mut items = MeshBuilder::default();
    let mut bars = MeshBuilder::default();
    let mut counts = MeshBuilder::default();
    gui::append_stack_icon(
        &mut blocks,
        &mut items,
        &mut bars,
        &mut counts,
        &ui.font,
        crate::game_shim::Stack::new(inventory_id(entry.icon), 1),
        x + ICON_X,
        y + ICON_Y,
        ui.res,
    );
    gui::draw_textured_mesh(gl, &blocks, &ui.shader, &ui.textures.terrain);
    gui::draw_textured_mesh(gl, &items, &ui.shader, &ui.textures.items);

    gui::end_overlay(gl);
}

/// Maps the achievement icon (a block/item id from the real world registry)
/// onto the `rosebed-inventory` id `append_stack_icon` renders.
fn inventory_id(id: achievements::world::Id) -> rosebed_inventory::inventory::Id {
    rosebed_inventory::inventory::Id::from_numeric(id.numeric())
}

/// `achievement_toast.argb`: unpack a packed ARGB integer into RGBA bytes.
#[allow(dead_code)]
fn argb(value: i32) -> [u8; 4] {
    let bits: u32 = value as u32;
    [
        (bits >> 16) as u8,
        (bits >> 8) as u8,
        bits as u8,
        (bits >> 24) as u8,
    ]
}
