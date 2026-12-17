//! Port of `src/render/screen/texture_packs.zig`.

use rosebed_atlas::atlas::{Atlas, Uv};
use rosebed_gl::Gl;
use rosebed_render_core::mesh_builder::MeshBuilder;
use rosebed_textures::texture_pack::Pack;

use rosebed_gui::button::{self, Button, HasButton};
use rosebed_gui::gui::{self, Scaled};
use rosebed_screens_world::scroll_list::{self, List, Thumb};

/// `builtin.target.cpu.arch.isWasm()`.
const WASM: bool = cfg!(target_arch = "wasm32");
/// `builtin.target.abi == .android or ... or builtin.target.os.tag == .ios`.
const ANDROID: bool = cfg!(any(target_os = "android", target_os = "ios"));

const TITLE_COLOR: [u8; 4] = [255, 255, 255, 255];
const FOLDER_INFO_COLOR: [u8; 4] = [128, 128, 128, 255];
const NAME_COLOR: [u8; 4] = [255, 255, 255, 255];
const DESCRIPTION_COLOR: [u8; 4] = [128, 128, 128, 255];
const SELECTED_COLOR: [u8; 4] = [128, 128, 128, 255];

const LIST_BOTTOM_MARGIN: f32 = 51.0;
const ROW_HEIGHT: f32 = ENTRY_HEIGHT - 4.0;
const THUMBNAIL_SIZE: f32 = 32.0;
const TEXT_LEFT_GAP: f32 = THUMBNAIL_SIZE + 2.0;
const EDGE_SHADOW_HEIGHT: f32 = 4.0;

/// Only the scrolling test reads this, exactly like the Zig original.
#[cfg(test)]
const SCROLLBAR_OFFSET: f32 = 124.0;

const TITLE: &str = "Select Texture Pack";
const FOLDER_INFO: &str = "(Place texture pack files here)";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Hit {
    Entry(usize),
    OpenFolder,
    Done,
}

const LIST: List = List::new(LIST_BOTTOM_MARGIN);

pub const ENTRY_HEIGHT: f32 = scroll_list::ENTRY_HEIGHT;

pub fn list_bottom(res: Scaled) -> f32 {
    LIST.list_bottom(res)
}

pub fn max_scroll(res: Scaled, count: usize) -> f32 {
    LIST.max_scroll(res, count)
}

pub fn clamp_scroll(res: Scaled, count: usize, scroll: f32) -> f32 {
    LIST.clamp_scroll(res, count, scroll)
}

pub fn scrollbar_thumb(res: Scaled, count: usize, scroll: f32) -> Option<Thumb> {
    LIST.scrollbar_thumb(res, count, scroll)
}

pub fn scrollbar_at(mouse_x: f32, mouse_y: f32, res: Scaled, count: usize) -> bool {
    LIST.scrollbar_at(mouse_x, mouse_y, res, count)
}

pub fn drag_scroll(res: Scaled, count: usize, scroll: f32, dy: f32) -> f32 {
    LIST.drag_scroll(res, count, scroll, dy)
}

fn entry_y(index: usize, scroll: f32) -> f32 {
    LIST.entry_y(index, scroll)
}

/// `rowClickY`: unused in the Zig original too, kept so the port is complete.
#[allow(dead_code)]
fn row_click_y(res: Scaled, index: usize) -> f32 {
    (scroll_list::LIST_TOP + scroll_list::ENTRY_PADDING + index as f32 * scroll_list::ENTRY_HEIGHT + 2.0)
        * res.factor
}

fn append_scrollbar(mesh: &mut MeshBuilder, res: Scaled, count: usize, scroll: f32) {
    LIST.append_scrollbar(mesh, res, count, scroll);
}

fn append_background(mesh: &mut MeshBuilder, res: Scaled, scroll: f32) {
    LIST.append_background(mesh, res, scroll);
}

#[derive(Clone, Debug)]
struct Entry {
    button: Button<'static>,
    hit: Hit,
}

impl HasButton for Entry {
    fn button(&self) -> Button<'_> {
        self.button
    }
}

fn buttons(res: Scaled) -> [Entry; 2] {
    let cx = (res.width / 2.0).floor();
    let y = res.height - 48.0;
    [
        Entry {
            button: Button {
                x: cx - 154.0,
                y,
                w: 150.0,
                label: "Open texture pack folder",
                enabled: !WASM && !ANDROID,
            },
            hit: Hit::OpenFolder,
        },
        Entry {
            button: Button {
                x: cx + 4.0,
                y,
                w: 150.0,
                label: "Done",
                enabled: true,
            },
            hit: Hit::Done,
        },
    ]
}

pub fn hit_at(mouse_x: f32, mouse_y: f32, res: Scaled, count: usize, scroll: f32) -> Option<Hit> {
    let gx = mouse_x / res.factor;
    let gy = mouse_y / res.factor;

    let bar = buttons(res);
    if let Some(index) = button::index_at(&bar, gx, gy) {
        return Some(bar[index].hit);
    }

    if let Some(index) = LIST.row_at(gx, gy, res, count, scroll) {
        return Some(Hit::Entry(index));
    }
    None
}

const WHOLE_TEXTURE: Uv = Uv {
    u0: 0.0,
    v0: 0.0,
    u1: 1.0,
    v1: 1.0,
};

pub fn draw(
    gl: &mut dyn Gl,
    ui: &gui::Ui,
    packs: &[Pack],
    thumbnails: &[Atlas],
    selected: Option<usize>,
    scroll: f32,
) {
    let gx = ui.mouse_x / ui.res.factor;
    let gy = ui.mouse_y / ui.res.factor;

    gui::begin_overlay(gl);

    let bottom = list_bottom(ui.res);
    let cx = (ui.res.width / 2.0).floor();
    let slot_left = cx - scroll_list::ENTRY_HALF_WIDTH + 2.0;

    let mut back = MeshBuilder::default();
    append_background(&mut back, ui.res, scroll);
    gui::draw_textured_mesh(gl, &back, &ui.shader, &ui.textures.dirt);

    let mut highlights = MeshBuilder::default();
    for (index, _) in packs.iter().enumerate() {
        let y = entry_y(index, scroll);
        if y + ROW_HEIGHT < scroll_list::LIST_TOP || y > bottom {
            continue;
        }
        if selected != Some(index) {
            continue;
        }

        gui::append_rect_color(
            &mut highlights,
            cx - scroll_list::ENTRY_HALF_WIDTH,
            y - 2.0,
            scroll_list::ENTRY_HALF_WIDTH * 2.0,
            scroll_list::ENTRY_HEIGHT,
            gui::OPAQUE_TEXEL,
            SELECTED_COLOR,
            ui.res,
        );
        gui::append_rect_color(
            &mut highlights,
            cx - scroll_list::ENTRY_HALF_WIDTH + 1.0,
            y - 1.0,
            scroll_list::ENTRY_HALF_WIDTH * 2.0 - 2.0,
            scroll_list::ENTRY_HEIGHT - 2.0,
            gui::OPAQUE_TEXEL,
            [0, 0, 0, 255],
            ui.res,
        );
    }
    gui::draw_textured_mesh(gl, &highlights, &ui.shader, &ui.textures.gui);

    for (index, (_, thumbnail)) in packs.iter().zip(thumbnails).enumerate() {
        let y = entry_y(index, scroll);
        if y + ROW_HEIGHT < scroll_list::LIST_TOP || y > bottom {
            continue;
        }

        let mut icon = MeshBuilder::default();
        gui::append_rect(&mut icon, slot_left, y, THUMBNAIL_SIZE, THUMBNAIL_SIZE, WHOLE_TEXTURE, ui.res);
        gui::draw_textured_mesh(gl, &icon, &ui.shader, thumbnail);
    }

    let mut entry_text = MeshBuilder::default();

    for (index, pack) in packs.iter().enumerate() {
        let y = entry_y(index, scroll);
        if y + ROW_HEIGHT < scroll_list::LIST_TOP || y > bottom {
            continue;
        }

        let text_x = slot_left + TEXT_LEFT_GAP;
        gui::append_text_color(&mut entry_text, &ui.font, &pack.name, text_x, y + 1.0, NAME_COLOR, ui.res);
        gui::append_text_color(&mut entry_text, &ui.font, &pack.lines[0], text_x, y + 12.0, DESCRIPTION_COLOR, ui.res);
        gui::append_text_color(&mut entry_text, &ui.font, &pack.lines[1], text_x, y + 22.0, DESCRIPTION_COLOR, ui.res);
    }
    gui::draw_textured_mesh(gl, &entry_text, &ui.shader, &ui.font);

    let mut backgrounds = MeshBuilder::default();
    let mut text = MeshBuilder::default();

    gui::draw_edge_bands(gl, *ui, scroll_list::LIST_TOP, bottom);
    gui::append_edge_shadows(&mut backgrounds, ui.res, scroll_list::LIST_TOP, bottom, EDGE_SHADOW_HEIGHT);
    append_scrollbar(&mut backgrounds, ui.res, packs.len(), scroll);

    for entry in buttons(ui.res) {
        let hovered = button::contains(&entry.button, gx, gy);
        button::append(&mut backgrounds, &mut text, &ui.font, entry.button, hovered, ui.res);
    }

    gui::append_centered_text(&mut text, &ui.font, TITLE.as_bytes(), 16.0, TITLE_COLOR, ui.res);

    let info_width = ui.font.string_width(FOLDER_INFO.as_bytes()) as f32;
    gui::append_text_color(
        &mut text,
        &ui.font,
        FOLDER_INFO.as_bytes(),
        cx - 77.0 - (info_width / 2.0).floor(),
        ui.res.height - 26.0,
        FOLDER_INFO_COLOR,
        ui.res,
    );

    gui::draw_textured_mesh(gl, &backgrounds, &ui.shader, &ui.textures.gui);
    gui::draw_textured_mesh(gl, &text, &ui.shader, &ui.font);

    gui::end_overlay(gl);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_two_buttons_sit_side_by_side_under_the_list() {
        let res = gui::scaled_resolution(640.0, 480.0, 1000.0);
        let pair = buttons(res);
        assert_eq!(pair[0].button.y, pair[1].button.y);
        assert!(pair[0].button.x + pair[0].button.w < pair[1].button.x);
        assert!(pair[0].button.y >= list_bottom(res));

        fn centre_of(b: &Button<'_>, res: Scaled) -> [f32; 2] {
            [(b.x + b.w / 2.0) * res.factor, (b.y + 10.0) * res.factor]
        }
        let open = centre_of(&pair[0].button, res);
        let done = centre_of(&pair[1].button, res);
        assert_eq!(Some(Hit::OpenFolder), hit_at(open[0], open[1], res, 3, 0.0));
        assert_eq!(Some(Hit::Done), hit_at(done[0], done[1], res, 3, 0.0));
    }

    #[test]
    fn dragging_the_thumb_the_length_of_its_travel_scrolls_the_whole_list() {
        let res = gui::scaled_resolution(640.0, 480.0, 1000.0);
        let x = ((res.width / 2.0).floor() + SCROLLBAR_OFFSET + 2.0) * res.factor;
        assert!(scrollbar_at(x, (scroll_list::LIST_TOP + 20.0) * res.factor, res, 40));
        assert!(!scrollbar_at(x, (scroll_list::LIST_TOP + 20.0) * res.factor, res, 2));

        let thumb = scrollbar_thumb(res, 40, 0.0).unwrap();
        let travel = list_bottom(res) - scroll_list::LIST_TOP - thumb.height;
        assert_eq!(max_scroll(res, 40), drag_scroll(res, 40, 0.0, travel));
        assert_eq!(0.0, drag_scroll(res, 40, 0.0, -10.0));
    }

    #[test]
    fn a_list_too_short_to_fill_the_view_is_pushed_down_to_sit_centred_in_it() {
        let res = gui::scaled_resolution(640.0, 480.0, 1000.0);
        let visible = list_bottom(res) - scroll_list::LIST_TOP - scroll_list::ENTRY_PADDING;

        for count in [1usize, 2, 3] {
            let leftover = visible - count as f32 * scroll_list::ENTRY_HEIGHT;
            let settled = clamp_scroll(res, count, 0.0);
            assert_eq!((-leftover / 2.0).trunc(), settled);

            let above = entry_y(0, settled) - scroll_list::LIST_TOP - scroll_list::ENTRY_PADDING;
            let below = list_bottom(res) - entry_y(count, settled);
            assert!((above - below).abs() <= 1.0);
        }
    }
}
