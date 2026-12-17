//! Port of `src/render/screen/scroll_list.zig`.
//!
//! The scrolling list the world picker builds on: entry geometry, scroll
//! clamping, the scrollbar thumb/drag math and the dirt background.
//!
//! The Zig original is a comptime factory - `List(bottom_margin)` returns a
//! type. Rust has no `f32` const generics, so [`List`] carries the margin as a
//! field instead; every formula is unchanged.

use rosebed_atlas::atlas::Uv;
use rosebed_gui::gui::{self, Scaled};
use rosebed_render_core::mesh_builder::MeshBuilder;

pub const LIST_TOP: f32 = 32.0;
pub const ENTRY_HEIGHT: f32 = 36.0;
pub const ENTRY_PADDING: f32 = 4.0;
pub const ENTRY_HALF_WIDTH: f32 = 110.0;
pub const DIRT_TILE_SCALE: f32 = 32.0;
pub const DIRT_TINT: [u8; 4] = [64, 64, 64, 255];
pub const LIST_DIRT_TINT: [u8; 4] = [32, 32, 32, 255];

const SCROLLBAR_OFFSET: f32 = 124.0;
const SCROLLBAR_WIDTH: f32 = 6.0;
const SCROLLBAR_TRACK: [u8; 4] = [0, 0, 0, 255];
const SCROLLBAR_THUMB: [u8; 4] = [128, 128, 128, 255];
const SCROLLBAR_HIGHLIGHT: [u8; 4] = [192, 192, 192, 255];

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Thumb {
    pub y: f32,
    pub height: f32,
}

/// The `List(bottom_margin)` type of the Zig original.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct List {
    pub bottom_margin: f32,
}

impl List {
    pub const fn new(bottom_margin: f32) -> List {
        List { bottom_margin }
    }

    pub fn list_bottom(&self, res: Scaled) -> f32 {
        res.height - self.bottom_margin
    }

    pub fn max_scroll(&self, res: Scaled, count: usize) -> f32 {
        let content = count as f32 * ENTRY_HEIGHT;
        let visible = self.list_bottom(res) - LIST_TOP - ENTRY_PADDING;
        let overflow = content - visible;
        if overflow < 0.0 {
            (overflow / 2.0).trunc()
        } else {
            overflow
        }
    }

    pub fn clamp_scroll(&self, res: Scaled, count: usize, scroll: f32) -> f32 {
        scroll.max(0.0).min(self.max_scroll(res, count))
    }

    pub fn entry_y(&self, index: usize, scroll: f32) -> f32 {
        LIST_TOP + ENTRY_PADDING - scroll + index as f32 * ENTRY_HEIGHT
    }

    pub fn row_at(
        &self,
        gx: f32,
        gy: f32,
        res: Scaled,
        count: usize,
        scroll: f32,
    ) -> Option<usize> {
        let cx = (res.width / 2.0).floor();
        if gy < LIST_TOP || gy >= self.list_bottom(res) {
            return None;
        }
        if gx < cx - ENTRY_HALF_WIDTH || gx > cx + ENTRY_HALF_WIDTH {
            return None;
        }

        let offset = gy - LIST_TOP + scroll - ENTRY_PADDING;
        if offset < 0.0 {
            return None;
        }
        let index = (offset / ENTRY_HEIGHT) as usize;
        if index < count { Some(index) } else { None }
    }

    pub fn scrollbar_thumb(&self, res: Scaled, count: usize, scroll: f32) -> Option<Thumb> {
        let bottom = self.list_bottom(res);
        let visible = bottom - LIST_TOP;
        let content = count as f32 * ENTRY_HEIGHT;
        let overflow = content - (visible - ENTRY_PADDING);
        if overflow <= 0.0 {
            return None;
        }

        let mut height = visible * visible / content;
        height = height.max(32.0).min(visible - 8.0);
        let y = LIST_TOP + scroll * (visible - height) / overflow;
        Some(Thumb {
            y: y.max(LIST_TOP),
            height,
        })
    }

    pub fn scrollbar_at(&self, mouse_x: f32, mouse_y: f32, res: Scaled, count: usize) -> bool {
        if self.scrollbar_thumb(res, count, 0.0).is_none() {
            return false;
        }
        let gx = mouse_x / res.factor;
        let gy = mouse_y / res.factor;
        let x = (res.width / 2.0).floor() + SCROLLBAR_OFFSET;
        gx >= x && gx <= x + SCROLLBAR_WIDTH && gy >= LIST_TOP && gy <= self.list_bottom(res)
    }

    pub fn drag_scroll(&self, res: Scaled, count: usize, scroll: f32, dy: f32) -> f32 {
        let Some(thumb) = self.scrollbar_thumb(res, count, scroll) else {
            return scroll;
        };
        let travel = self.list_bottom(res) - LIST_TOP - thumb.height;
        self.clamp_scroll(
            res,
            count,
            scroll + dy * self.max_scroll(res, count) / travel,
        )
    }

    pub fn append_scrollbar(&self, mesh: &mut MeshBuilder, res: Scaled, count: usize, scroll: f32) {
        let Some(thumb) = self.scrollbar_thumb(res, count, scroll) else {
            return;
        };
        let x = (res.width / 2.0).floor() + SCROLLBAR_OFFSET;
        let bottom = self.list_bottom(res);

        gui::append_rect_color(
            mesh,
            x,
            LIST_TOP,
            SCROLLBAR_WIDTH,
            bottom - LIST_TOP,
            gui::OPAQUE_TEXEL,
            SCROLLBAR_TRACK,
            res,
        );
        gui::append_rect_color(
            mesh,
            x,
            thumb.y,
            SCROLLBAR_WIDTH,
            thumb.height,
            gui::OPAQUE_TEXEL,
            SCROLLBAR_THUMB,
            res,
        );
        gui::append_rect_color(
            mesh,
            x,
            thumb.y,
            SCROLLBAR_WIDTH - 1.0,
            thumb.height - 1.0,
            gui::OPAQUE_TEXEL,
            SCROLLBAR_HIGHLIGHT,
            res,
        );
    }

    pub fn append_background(&self, mesh: &mut MeshBuilder, res: Scaled, scroll: f32) {
        let dirt_uv = Uv {
            u0: 0.0,
            v0: 0.0,
            u1: res.width / DIRT_TILE_SCALE,
            v1: res.height / DIRT_TILE_SCALE,
        };
        gui::append_rect_color(
            mesh, 0.0, 0.0, res.width, res.height, dirt_uv, DIRT_TINT, res,
        );

        let bottom = self.list_bottom(res);
        let list_uv = Uv {
            u0: 0.0,
            v0: (LIST_TOP + scroll) / DIRT_TILE_SCALE,
            u1: res.width / DIRT_TILE_SCALE,
            v1: (bottom + scroll) / DIRT_TILE_SCALE,
        };
        gui::append_rect_color(
            mesh,
            0.0,
            LIST_TOP,
            res.width,
            bottom - LIST_TOP,
            list_uv,
            LIST_DIRT_TINT,
            res,
        );
    }
}
