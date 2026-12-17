//! Port of `src/render/screen/stats.zig`.

use rosebed_atlas::atlas::Uv;
use rosebed_font::font::Font;
use rosebed_gl::Gl;
use rosebed_inventory::inventory::ItemStack;
use rosebed_render_core::mesh_builder::MeshBuilder;
use rosebed_stats::stats::{self, world, General, Kind, Stats};

use crate::shims::button::{self, Button, HasButton};
use crate::shims::gui::{self, Scaled};

const DIRT_TILE_SCALE: f32 = 32.0;
const LIST_DIRT_TINT: [u8; 4] = [32, 32, 32, 255];
const TITLE_COLOR: [u8; 4] = [255, 255, 255, 255];
const ROW_COLOR: [u8; 4] = [255, 255, 255, 255];
const ALTERNATE_ROW_COLOR: [u8; 4] = [144, 144, 144, 255];
const SCROLLBAR_TRACK: [u8; 4] = [0, 0, 0, 255];
const SCROLLBAR_THUMB: [u8; 4] = [128, 128, 128, 255];
const SCROLLBAR_HIGHLIGHT: [u8; 4] = [192, 192, 192, 255];
const TOOLTIP_BACKGROUND: [u8; 4] = [0, 0, 0, 192];

pub const LIST_TOP: f32 = 32.0;
const LIST_BOTTOM_MARGIN: f32 = 64.0;
const GENERAL_ROW_HEIGHT: f32 = 10.0;
const TABLE_ROW_HEIGHT: f32 = 20.0;
const TABLE_HEADER_HEIGHT: f32 = 20.0;
const LIST_HALF_WIDTH: f32 = 110.0;
const CONTENT_OFFSET: f32 = 92.0 + 16.0;
const GENERAL_VALUE_X: f32 = 2.0 + 213.0;
const ICON_COLUMN_X: f32 = 40.0;
const EDGE_SHADOW_HEIGHT: f32 = 4.0;
const SCROLLBAR_OFFSET: f32 = 124.0;
const SCROLLBAR_WIDTH: f32 = 6.0;

const SLOT_TEXTURE_SIZE: f32 = 128.0;
const SPRITE_SIZE: f32 = 18.0;

const COLUMN_VALUE_X: [f32; 3] = [115.0, 165.0, 215.0];
const COLUMN_ARROW_X: [f32; 3] = [79.0, 129.0, 179.0];

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Tab {
    #[default]
    General,
    Blocks,
    Items,
}

impl Tab {
    fn index(self) -> usize {
        self as usize
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Sort {
    pub column: usize,
    pub ascending: bool,
}

#[derive(Clone, Debug, Default)]
pub struct State {
    pub tab: Tab,
    pub scroll: [f32; 3],
    pub sort: [Option<Sort>; 3],
    pub pressed: Option<usize>,
    pub blocks: Vec<world::Id>,
    pub items: Vec<world::Id>,
}

impl State {
    pub fn init(source: &Stats) -> State {
        State {
            blocks: stats::block_rows(source),
            items: stats::item_rows(source),
            ..State::default()
        }
    }

    pub fn deinit(&mut self) {
        // Dropping the vectors is the free; the reset mirrors `self.* = .{}`.
        *self = State::default();
    }

    pub fn scroll_of(&self) -> f32 {
        self.scroll[self.tab.index()]
    }

    pub fn rows(&self) -> &[world::Id] {
        match self.tab {
            Tab::General => &self.blocks[0..0],
            Tab::Blocks => &self.blocks,
            Tab::Items => &self.items,
        }
    }

    pub fn rows_mut(&mut self) -> &mut [world::Id] {
        match self.tab {
            Tab::General => &mut self.blocks[0..0],
            Tab::Blocks => &mut self.blocks,
            Tab::Items => &mut self.items,
        }
    }

    pub fn count(&self) -> usize {
        match self.tab {
            Tab::General => General::ALL.len(),
            Tab::Blocks => self.blocks.len(),
            Tab::Items => self.items.len(),
        }
    }
}

pub fn column_kind(tab: Tab, column: usize) -> Kind {
    match tab {
        Tab::General => unreachable!("the general tab has no columns"),
        Tab::Blocks => match column {
            0 => Kind::Crafted,
            1 => Kind::Used,
            _ => Kind::Mined,
        },
        Tab::Items => match column {
            0 => Kind::Depleted,
            1 => Kind::Crafted,
            _ => Kind::Used,
        },
    }
}

fn column_label(tab: Tab, column: usize) -> &'static str {
    match column_kind(tab, column) {
        Kind::Crafted => "Times Crafted",
        Kind::Used => "Times Used",
        Kind::Mined => "Times Mined",
        Kind::Depleted => "Times Depleted",
    }
}

fn column_sprite_x(kind: Kind) -> f32 {
    match kind {
        Kind::Crafted => 18.0,
        Kind::Used => 36.0,
        Kind::Mined => 54.0,
        Kind::Depleted => 72.0,
    }
}

pub fn list_bottom(res: Scaled) -> f32 {
    res.height - LIST_BOTTOM_MARGIN
}

fn row_height(tab: Tab) -> f32 {
    if tab == Tab::General {
        GENERAL_ROW_HEIGHT
    } else {
        TABLE_ROW_HEIGHT
    }
}

fn header_height(tab: Tab) -> f32 {
    if tab == Tab::General { 0.0 } else { TABLE_HEADER_HEIGHT }
}

fn content_left(res: Scaled) -> f32 {
    (res.width / 2.0).floor() - CONTENT_OFFSET
}

pub fn scroll_limit(res: Scaled, state: &State) -> f32 {
    let content = state.count() as f32 * row_height(state.tab) + header_height(state.tab);
    let slack = content - (list_bottom(res) - LIST_TOP - 4.0);
    if slack < 0.0 {
        return (slack / 2.0).trunc();
    }
    slack
}

pub fn scroll_step(tab: Tab) -> f32 {
    (row_height(tab) * 2.0 / 3.0).trunc()
}

pub fn clamp_scroll(res: Scaled, state: &State, scroll: f32) -> f32 {
    scroll.max(0.0).min(scroll_limit(res, state))
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Thumb {
    pub y: f32,
    pub height: f32,
}

pub fn scrollbar_thumb(res: Scaled, state: &State) -> Option<Thumb> {
    let overflow = scroll_limit(res, state);
    if overflow <= 0.0 {
        return None;
    }

    let visible = list_bottom(res) - LIST_TOP;
    let content = state.count() as f32 * row_height(state.tab) + header_height(state.tab);
    let mut height = visible * visible / content;
    height = height.clamp(32.0, visible - 8.0);
    let y = state.scroll_of() * (visible - height) / overflow + LIST_TOP;
    Some(Thumb {
        y: y.max(LIST_TOP),
        height,
    })
}

pub fn scrollbar_at(mouse_x: f32, mouse_y: f32, res: Scaled, state: &State) -> bool {
    if scrollbar_thumb(res, state).is_none() {
        return false;
    }
    let gx = mouse_x / res.factor;
    let gy = mouse_y / res.factor;
    let x = (res.width / 2.0).floor() + SCROLLBAR_OFFSET;
    gx >= x && gx <= x + SCROLLBAR_WIDTH && gy >= LIST_TOP && gy <= list_bottom(res)
}

pub fn drag_scroll(res: Scaled, state: &State, dy: f32) -> f32 {
    let Some(thumb) = scrollbar_thumb(res, state) else {
        return state.scroll_of();
    };
    let travel = list_bottom(res) - LIST_TOP - thumb.height;
    clamp_scroll(
        res,
        state,
        state.scroll_of() + dy * scroll_limit(res, state) / travel,
    )
}

pub fn apply_sort(state: &mut State, source: &Stats, column: usize) {
    let current = state.sort[state.tab.index()];
    let next: Option<Sort> = match current {
        Some(sort) => {
            if sort.column != column {
                Some(Sort {
                    column,
                    ascending: false,
                })
            } else if !sort.ascending {
                Some(Sort {
                    column,
                    ascending: true,
                })
            } else {
                None
            }
        }
        None => Some(Sort {
            column,
            ascending: false,
        }),
    };

    state.sort[state.tab.index()] = next;
    let tab = state.tab;
    let kind = next.map(|value| column_kind(tab, value.column));
    let ascending = next.is_some_and(|value| value.ascending);
    stats::sort_rows(state.rows_mut(), source, kind, ascending);
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Hit {
    Done,
    Tab(Tab),
    Header(usize),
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

fn buttons(res: Scaled, state: &State) -> [Entry; 4] {
    let cx = (res.width / 2.0).floor();
    let bottom = res.height;
    [
        Entry {
            button: Button {
                x: cx + 4.0,
                y: bottom - 28.0,
                w: 150.0,
                label: "Done",
                enabled: true,
            },
            hit: Hit::Done,
        },
        Entry {
            button: Button {
                x: cx - 154.0,
                y: bottom - 52.0,
                w: 100.0,
                label: "General",
                enabled: true,
            },
            hit: Hit::Tab(Tab::General),
        },
        Entry {
            button: Button {
                x: cx - 46.0,
                y: bottom - 52.0,
                w: 100.0,
                label: "Blocks",
                enabled: !state.blocks.is_empty(),
            },
            hit: Hit::Tab(Tab::Blocks),
        },
        Entry {
            button: Button {
                x: cx + 62.0,
                y: bottom - 52.0,
                w: 100.0,
                label: "Items",
                enabled: !state.items.is_empty(),
            },
            hit: Hit::Tab(Tab::Items),
        },
    ]
}

fn row_at(res: Scaled, state: &State, gx: f32, gy: f32) -> Option<usize> {
    let cx = (res.width / 2.0).floor();
    if gx < cx - LIST_HALF_WIDTH || gx > cx + LIST_HALF_WIDTH {
        return None;
    }
    let offset = gy - LIST_TOP - header_height(state.tab) + state.scroll_of() - 4.0;
    if offset < 0.0 {
        return None;
    }
    let index = (offset / row_height(state.tab)) as usize;
    if index >= state.count() {
        return None;
    }
    Some(index)
}

pub fn hit_at(mouse_x: f32, mouse_y: f32, res: Scaled, state: &State) -> Option<Hit> {
    let gx = mouse_x / res.factor;
    let gy = mouse_y / res.factor;

    let list = buttons(res, state);
    if let Some(index) = button::index_at(&list, gx, gy) {
        return Some(list[index].hit);
    }

    if state.tab == Tab::General {
        return None;
    }
    if gy < LIST_TOP || gy > list_bottom(res) {
        return None;
    }

    let cx = (res.width / 2.0).floor();
    if gx < cx - LIST_HALF_WIDTH || gx > cx + LIST_HALF_WIDTH {
        return None;
    }
    if gy - LIST_TOP - header_height(state.tab) + state.scroll_of() - 4.0 >= 0.0 {
        return None;
    }

    let local = gx - (cx - LIST_HALF_WIDTH);
    for (column, start) in COLUMN_ARROW_X.iter().enumerate() {
        if local >= *start && local < *start + 36.0 {
            return Some(Hit::Header(column));
        }
    }
    None
}

fn append_sprite(mesh: &mut MeshBuilder, x: f32, y: f32, tex_x: f32, tex_y: f32, res: Scaled) {
    gui::append_rect(
        mesh,
        x,
        y,
        SPRITE_SIZE,
        SPRITE_SIZE,
        gui::pixel_uv(tex_x, tex_y, SPRITE_SIZE, SPRITE_SIZE, SLOT_TEXTURE_SIZE, SLOT_TEXTURE_SIZE),
        res,
    );
}

fn append_value(
    mesh: &mut MeshBuilder,
    font: &Font,
    value: Option<i32>,
    unit: stats::Unit,
    right: f32,
    y: f32,
    color: [u8; 4],
    res: Scaled,
) {
    let mut buffer = [0u8; 32];
    let text: &[u8] = match value {
        Some(number) => stats::format_value(&mut buffer, unit, number),
        None => b"-",
    };
    let width = font.string_width(text) as f32;
    gui::append_text_no_shadow(mesh, font, text, right - width, y, color, res);
}

/// `world.Id` -> the inventory's stack id, so the real icon renderer can be
/// used. Both sides wrap the same backing block/item numbers.
fn stack(id: world::Id) -> ItemStack {
    use rosebed_inventory::inventory as inv;

    let id = match id {
        world::Id::Block(block) => inv::Id::Block(inv::Block::from_id(block.backing_int())),
        world::Id::Item(item) => inv::Id::Item(inv::Item::from_raw(item.backing_int())),
    };
    ItemStack::new(id, 1)
}

fn draw_tooltip(gl: &mut dyn Gl, ui: &gui::Ui, text: &str) {
    if text.is_empty() {
        return;
    }
    let x = ui.mouse_x / ui.res.factor + 12.0;
    let y = ui.mouse_y / ui.res.factor - 12.0;
    let width = ui.font.string_width(text.as_bytes()) as f32;

    let mut background = MeshBuilder::default();
    gui::append_rect_color(
        &mut background,
        x - 3.0,
        y - 3.0,
        width + 6.0,
        14.0,
        gui::OPAQUE_TEXEL,
        TOOLTIP_BACKGROUND,
        ui.res,
    );
    gui::draw_color_mesh(gl, &background, &ui.shader);

    let mut label = MeshBuilder::default();
    gui::append_text_color(&mut label, &ui.font, text.as_bytes(), x, y, TITLE_COLOR, ui.res);
    gui::draw_textured_mesh(gl, &label, &ui.shader, &ui.font);
}

fn tooltip_text(ui: &gui::Ui, state: &State) -> Option<&'static str> {
    if state.tab == Tab::General {
        return None;
    }
    let gx = ui.mouse_x / ui.res.factor;
    let gy = ui.mouse_y / ui.res.factor;
    if gy < LIST_TOP || gy > list_bottom(ui.res) {
        return None;
    }

    let left = content_left(ui.res);
    if let Some(index) = row_at(ui.res, state, gx, gy) {
        if gx < left + ICON_COLUMN_X || gx > left + ICON_COLUMN_X + 20.0 {
            return None;
        }
        return Some(stats::display_name(state.rows()[index]));
    }

    for (column, right) in COLUMN_VALUE_X.iter().enumerate() {
        if gx >= left + right - SPRITE_SIZE && gx <= left + right {
            return Some(column_label(state.tab, column));
        }
    }
    None
}

pub fn draw(gl: &mut dyn Gl, ui: &gui::Ui, state: &State, source: &Stats) {
    let gx = ui.mouse_x / ui.res.factor;
    let gy = ui.mouse_y / ui.res.factor;

    gui::begin_overlay(gl);

    let bottom = list_bottom(ui.res);
    let left = content_left(ui.res);
    let origin_y = LIST_TOP + 4.0 - state.scroll_of();

    let mut band = MeshBuilder::default();
    let band_uv = Uv {
        u0: 0.0,
        v0: (LIST_TOP + state.scroll_of()) / DIRT_TILE_SCALE,
        u1: ui.res.width / DIRT_TILE_SCALE,
        v1: (bottom + state.scroll_of()) / DIRT_TILE_SCALE,
    };
    gui::append_rect_color(&mut band, 0.0, LIST_TOP, ui.res.width, bottom - LIST_TOP, band_uv, LIST_DIRT_TINT, ui.res);
    gui::draw_textured_mesh(gl, &band, &ui.shader, &ui.textures.dirt);

    let mut sprites = MeshBuilder::default();
    let mut block_icons = MeshBuilder::default();
    let mut item_icons = MeshBuilder::default();
    let mut bars = MeshBuilder::default();
    let mut row_text = MeshBuilder::default();

    if state.tab != Tab::General {
        for (column, right) in COLUMN_VALUE_X.iter().enumerate() {
            let held = state.pressed == Some(column);
            let x = left + right - SPRITE_SIZE;
            append_sprite(&mut sprites, x, origin_y + 1.0, 0.0, if held { 0.0 } else { SPRITE_SIZE }, ui.res);
            let nudge: f32 = if held { 1.0 } else { 0.0 };
            append_sprite(
                &mut sprites,
                x + nudge,
                origin_y + 1.0 + nudge,
                column_sprite_x(column_kind(state.tab, column)),
                SPRITE_SIZE,
                ui.res,
            );
        }

        if let Some(sort) = state.sort[state.tab.index()] {
            append_sprite(
                &mut sprites,
                left + COLUMN_ARROW_X[sort.column],
                origin_y + 1.0,
                if sort.ascending { 36.0 } else { SPRITE_SIZE },
                0.0,
                ui.res,
            );
        }
    }

    if state.tab == Tab::General {
        for (index, general) in General::ALL.iter().enumerate() {
            let y = origin_y + index as f32 * GENERAL_ROW_HEIGHT;
            if y > bottom || y + GENERAL_ROW_HEIGHT - 4.0 < LIST_TOP {
                continue;
            }
            let color = if index % 2 == 0 { ROW_COLOR } else { ALTERNATE_ROW_COLOR };
            gui::append_text_no_shadow(&mut row_text, &ui.font, general.label().as_bytes(), left + 2.0, y + 1.0, color, ui.res);
            append_value(
                &mut row_text,
                &ui.font,
                Some(source.get(stats::Key::General(*general))),
                general.unit(),
                left + GENERAL_VALUE_X,
                y + 1.0,
                color,
                ui.res,
            );
        }
    } else {
        for (index, id) in state.rows().iter().enumerate() {
            let y = origin_y + TABLE_HEADER_HEIGHT + index as f32 * TABLE_ROW_HEIGHT;
            if y > bottom || y + TABLE_ROW_HEIGHT - 4.0 < LIST_TOP {
                continue;
            }
            let color = if index % 2 == 0 { ROW_COLOR } else { ALTERNATE_ROW_COLOR };

            append_sprite(&mut sprites, left + ICON_COLUMN_X + 1.0, y + 1.0, 0.0, 0.0, ui.res);
            gui::append_stack_icon(
                &mut block_icons,
                &mut item_icons,
                &mut bars,
                &mut row_text,
                &ui.font,
                stack(*id),
                left + ICON_COLUMN_X + 2.0,
                y + 2.0,
                ui.res,
            );

            for (column, right) in COLUMN_VALUE_X.iter().enumerate() {
                append_value(
                    &mut row_text,
                    &ui.font,
                    source.value(stats::key(column_kind(state.tab, column), *id)),
                    stats::Unit::Count,
                    left + right,
                    y + 5.0,
                    color,
                    ui.res,
                );
            }
        }
    }

    gui::draw_textured_mesh(gl, &sprites, &ui.shader, &ui.textures.slot);
    gui::draw_textured_mesh(gl, &block_icons, &ui.shader, &ui.textures.terrain);
    gui::draw_textured_mesh(gl, &item_icons, &ui.shader, &ui.textures.items);
    gui::draw_color_mesh(gl, &bars, &ui.shader);
    gui::draw_textured_mesh(gl, &row_text, &ui.shader, &ui.font);

    gui::draw_edge_bands(gl, *ui, LIST_TOP, bottom);

    let mut overlays = MeshBuilder::default();
    gui::append_edge_shadows(&mut overlays, ui.res, LIST_TOP, bottom, EDGE_SHADOW_HEIGHT);
    append_scrollbar(&mut overlays, ui.res, state);

    let mut overlay_text = MeshBuilder::default();
    button::append_all(&mut overlays, &mut overlay_text, &ui.font, &buttons(ui.res, state), gx, gy, ui.res);

    let title = "Statistics";
    gui::append_centered_text(&mut overlay_text, &ui.font, title.as_bytes(), 20.0, TITLE_COLOR, ui.res);

    gui::draw_textured_mesh(gl, &overlays, &ui.shader, &ui.textures.gui);
    gui::draw_textured_mesh(gl, &overlay_text, &ui.shader, &ui.font);

    if let Some(text) = tooltip_text(ui, state) {
        draw_tooltip(gl, ui, text);
    }

    gui::end_overlay(gl);
}

fn append_scrollbar(mesh: &mut MeshBuilder, res: Scaled, state: &State) {
    let Some(thumb) = scrollbar_thumb(res, state) else {
        return;
    };
    let x = (res.width / 2.0).floor() + SCROLLBAR_OFFSET;
    let visible = list_bottom(res) - LIST_TOP;

    gui::append_rect_color(mesh, x, LIST_TOP, SCROLLBAR_WIDTH, visible, gui::OPAQUE_TEXEL, SCROLLBAR_TRACK, res);
    gui::append_rect_color(mesh, x, thumb.y, SCROLLBAR_WIDTH, thumb.height, gui::OPAQUE_TEXEL, SCROLLBAR_THUMB, res);
    gui::append_rect_color(mesh, x, thumb.y, SCROLLBAR_WIDTH - 1.0, thumb.height - 1.0, gui::OPAQUE_TEXEL, SCROLLBAR_HIGHLIGHT, res);
}

#[cfg(test)]
mod tests {
    use super::*;
    use rosebed_stats::stats::world::{Block, Id, Item};

    #[test]
    fn the_tab_buttons_stay_disabled_until_their_list_has_rows() {
        let res = gui::scaled_resolution(640.0, 480.0, 1000.0);
        let cx = (res.width / 2.0).floor();
        let y = (res.height - 52.0 + 10.0) * res.factor;

        let empty = State::default();
        assert_eq!(Some(Hit::Tab(Tab::General)), hit_at((cx - 100.0) * res.factor, y, res, &empty));
        assert_eq!(None, hit_at((cx + 4.0) * res.factor, y, res, &empty));
        assert_eq!(None, hit_at((cx + 112.0) * res.factor, y, res, &empty));

        let filled = State {
            blocks: vec![Id::Block(Block::stone)],
            items: vec![Id::Item(Item::stick)],
            ..State::default()
        };
        assert_eq!(Some(Hit::Tab(Tab::Blocks)), hit_at((cx + 4.0) * res.factor, y, res, &filled));
        assert_eq!(Some(Hit::Tab(Tab::Items)), hit_at((cx + 112.0) * res.factor, y, res, &filled));
    }

    #[test]
    fn dragging_the_thumb_the_length_of_its_travel_scrolls_the_whole_list() {
        let res = gui::scaled_resolution(640.0, 480.0, 1000.0);
        let many = [Id::Block(Block::stone); 64];
        let filled = State {
            tab: Tab::Blocks,
            blocks: many.to_vec(),
            ..State::default()
        };

        let x = ((res.width / 2.0).floor() + SCROLLBAR_OFFSET + 2.0) * res.factor;
        assert!(scrollbar_at(x, (LIST_TOP + 20.0) * res.factor, res, &filled));
        assert!(!scrollbar_at((res.width / 2.0).floor() * res.factor, (LIST_TOP + 20.0) * res.factor, res, &filled));

        let thumb = scrollbar_thumb(res, &filled).unwrap();
        let travel = list_bottom(res) - LIST_TOP - thumb.height;
        assert_eq!(scroll_limit(res, &filled), drag_scroll(res, &filled, travel));
        assert_eq!(0.0, drag_scroll(res, &filled, -10.0));
    }

    #[test]
    fn the_column_headers_only_respond_on_the_table_tabs() {
        let res = gui::scaled_resolution(640.0, 480.0, 1000.0);
        let cx = (res.width / 2.0).floor();
        let header_y = (LIST_TOP + 8.0) * res.factor;

        let table = State {
            tab: Tab::Blocks,
            blocks: vec![Id::Block(Block::stone)],
            ..State::default()
        };
        assert_eq!(Some(Hit::Header(0)), hit_at((cx - LIST_HALF_WIDTH + 90.0) * res.factor, header_y, res, &table));
        assert_eq!(Some(Hit::Header(1)), hit_at((cx - LIST_HALF_WIDTH + 140.0) * res.factor, header_y, res, &table));
        assert_eq!(Some(Hit::Header(2)), hit_at((cx - LIST_HALF_WIDTH + 190.0) * res.factor, header_y, res, &table));
        assert_eq!(None, hit_at((cx - LIST_HALF_WIDTH + 10.0) * res.factor, header_y, res, &table));

        let general = State {
            tab: Tab::General,
            ..State::default()
        };
        assert_eq!(None, hit_at((cx - LIST_HALF_WIDTH + 90.0) * res.factor, header_y, res, &general));
    }

    #[test]
    fn clicking_a_header_cycles_descending_ascending_and_back_to_unsorted() {
        let mut source = Stats::default();
        source.mine(Block::stone);

        let mut state = State {
            tab: Tab::Blocks,
            blocks: vec![Id::Block(Block::stone)],
            ..State::default()
        };

        apply_sort(&mut state, &source, 2);
        assert_eq!(Some(Sort { column: 2, ascending: false }), state.sort[Tab::Blocks.index()]);
        apply_sort(&mut state, &source, 2);
        assert_eq!(Some(Sort { column: 2, ascending: true }), state.sort[Tab::Blocks.index()]);
        apply_sort(&mut state, &source, 2);
        assert_eq!(None, state.sort[Tab::Blocks.index()]);
        apply_sort(&mut state, &source, 0);
        assert_eq!(Some(Sort { column: 0, ascending: false }), state.sort[Tab::Blocks.index()]);
        apply_sort(&mut state, &source, 1);
        assert_eq!(Some(Sort { column: 1, ascending: false }), state.sort[Tab::Blocks.index()]);
    }

    #[test]
    fn a_list_shorter_than_the_view_sits_at_half_its_slack_as_bind_amount_scrolled_leaves_it() {
        let res = gui::scaled_resolution(640.0, 480.0, 1000.0);
        let short = State {
            tab: Tab::Blocks,
            blocks: vec![Id::Block(Block::stone)],
            ..State::default()
        };
        assert!(scroll_limit(res, &short) < 0.0);
        assert_eq!(scroll_limit(res, &short), clamp_scroll(res, &short, 0.0));

        let many = [Id::Block(Block::stone); 64];
        let filled = State {
            tab: Tab::Blocks,
            blocks: many.to_vec(),
            ..State::default()
        };
        assert!(scroll_limit(res, &filled) > 0.0);
        assert_eq!(0.0, clamp_scroll(res, &filled, -10.0));
        assert_eq!(scroll_limit(res, &filled), clamp_scroll(res, &filled, 100_000.0));
    }
}
