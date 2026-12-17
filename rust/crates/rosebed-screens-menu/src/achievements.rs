//! Port of `src/render/screen/achievements.zig`: the achievements map screen.
//!
//! The map pans over a procedural cave background, draws the achievement tree
//! (links, plates, icons) and a tooltip for whatever the cursor is over.

use rosebed_achievements::achievements;
use rosebed_atlas::atlas::{tile_uv, Uv};
use rosebed_block::block::{Block, Side};
use rosebed_core::world::JavaRandom;
use rosebed_gl::constants::SCISSOR_TEST;
use rosebed_gl::Gl;
use rosebed_gui::button;
use rosebed_gui::gui::{self, Scaled};
use rosebed_inventory::inventory::{self, ItemStack};
use rosebed_render_core::mesh_builder::MeshBuilder;
use rosebed_render_gl::text_wrap;
use rosebed_stats::stats::Stats;

pub const WINDOW_WIDTH: f32 = 256.0;
pub const WINDOW_HEIGHT: f32 = 202.0;
pub const MAP_WIDTH: f32 = 224.0;
pub const MAP_HEIGHT: f32 = 155.0;
pub const MAP_INSET_X: f32 = 16.0;
pub const MAP_INSET_Y: f32 = 17.0;
pub const CELL: f32 = 24.0;
pub const PLATE: f32 = 26.0;
pub const ICON_INSET: f32 = 3.0;
pub const TEXTURE_SIZE: f32 = 256.0;
pub const TERRAIN_TILE: f32 = 16.0;

const START_SPAN: f64 = 141.0;
const GLIDE: f64 = 0.85;
const SETTLE_SQUARED: f64 = 4.0;

const TITLE_COLOR: [u8; 4] = [64, 64, 64, 255];
const TOOLTIP_BACKGROUND: [u8; 4] = [0, 0, 0, 192];
const DESCRIPTION_COLOR: [u8; 4] = [160, 160, 160, 255];
const REQUIRES_COLOR: [u8; 4] = [112, 80, 80, 255];
const TAKEN_COLOR: [u8; 4] = [144, 144, 255, 255];
const NAME_OPEN: [u8; 4] = [255, 255, 255, 255];
const NAME_OPEN_SPECIAL: [u8; 4] = [255, 255, 128, 255];
const NAME_LOCKED: [u8; 4] = [128, 128, 128, 255];
const NAME_LOCKED_SPECIAL: [u8; 4] = [128, 128, 64, 255];
const LINK_UNLOCKED: [u8; 4] = [112, 112, 112, 255];
const LINK_LOCKED: [u8; 4] = [0, 0, 0, 255];
const LINK_OPEN: [u8; 3] = [0, 255, 0];
const LOCKED_ICON_SHADE: f32 = 0.1;

pub const TITLE: &str = "Achievements";
pub const DONE_LABEL: &str = "Done";
const TOOLTIP_MIN_WIDTH: u32 = 120;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Hit {
    Done,
}

pub fn pan_left() -> f64 {
    f64::from(achievements::BOUNDS.min_column) * f64::from(CELL) - 112.0
}

pub fn pan_top() -> f64 {
    f64::from(achievements::BOUNDS.min_row) * f64::from(CELL) - 112.0
}

pub fn pan_right() -> f64 {
    f64::from(achievements::BOUNDS.max_column) * f64::from(CELL) - 77.0
}

pub fn pan_bottom() -> f64 {
    f64::from(achievements::BOUNDS.max_row) * f64::from(CELL) - 77.0
}

fn clamp_pan(x: f64, y: f64) -> [f64; 2] {
    let mut out = [x, y];
    if out[0] < pan_left() {
        out[0] = pan_left();
    }
    if out[1] < pan_top() {
        out[1] = pan_top();
    }
    if out[0] >= pan_right() {
        out[0] = pan_right() - 1.0;
    }
    if out[1] >= pan_bottom() {
        out[1] = pan_bottom() - 1.0;
    }
    out
}

#[derive(Clone, Copy, Debug)]
pub struct State {
    pub pan: [f64; 2],
    pub prev: [f64; 2],
    pub target: [f64; 2],
    pub grabbed: bool,
    pub last_mouse: [f32; 2],
}

impl Default for State {
    fn default() -> State {
        let start = State::start_pan();
        State {
            pan: start,
            prev: start,
            target: start,
            grabbed: false,
            last_mouse: [0.0, 0.0],
        }
    }
}

impl State {
    pub fn start_pan() -> [f64; 2] {
        let home = achievements::Id::OpenInventory.def();
        [
            f64::from(home.column) * f64::from(CELL) - (START_SPAN / 2.0).trunc() - 12.0,
            f64::from(home.row) * f64::from(CELL) - (START_SPAN / 2.0).trunc(),
        ]
    }

    pub fn tick(&mut self) {
        self.prev = self.pan;
        let dx = self.target[0] - self.pan[0];
        let dy = self.target[1] - self.pan[1];
        if dx * dx + dy * dy < SETTLE_SQUARED {
            self.pan[0] += dx;
            self.pan[1] += dy;
        } else {
            self.pan[0] += dx * GLIDE;
            self.pan[1] += dy * GLIDE;
        }
    }

    pub fn drag(&mut self, mouse_x: f32, mouse_y: f32, res: Scaled, pressed: bool) {
        if !pressed {
            self.grabbed = false;
            return;
        }

        let gx = mouse_x / res.factor;
        let gy = mouse_y / res.factor;
        if inside_map(gx, gy, res) {
            if !self.grabbed {
                self.grabbed = true;
            } else {
                self.target[0] -= f64::from(gx - self.last_mouse[0]);
                self.target[1] -= f64::from(gy - self.last_mouse[1]);
                self.pan = self.target;
                self.prev = self.target;
            }
            self.last_mouse = [gx, gy];
        }

        self.target = clamp_pan(self.target[0], self.target[1]);
    }

    pub fn view(&self, partial: f32) -> [f64; 2] {
        let at = f64::from(partial);
        let x = self.prev[0] + (self.pan[0] - self.prev[0]) * at;
        let y = self.prev[1] + (self.pan[1] - self.prev[1]) * at;
        clamp_pan(x.floor(), y.floor())
    }
}

pub fn window_left(res: Scaled) -> f32 {
    ((res.width - WINDOW_WIDTH) / 2.0).floor()
}

pub fn window_top(res: Scaled) -> f32 {
    ((res.height - WINDOW_HEIGHT) / 2.0).floor()
}

fn map_left(res: Scaled) -> f32 {
    window_left(res) + MAP_INSET_X
}

fn map_top(res: Scaled) -> f32 {
    window_top(res) + MAP_INSET_Y
}

fn inside_map(gx: f32, gy: f32, res: Scaled) -> bool {
    let left = window_left(res) + 8.0;
    let top = window_top(res) + 17.0;
    gx >= left && gx < left + MAP_WIDTH && gy >= top && gy < top + MAP_HEIGHT
}

fn done_button(res: Scaled) -> button::Button<'static> {
    button::Button {
        x: (res.width / 2.0).floor() + 24.0,
        y: (res.height / 2.0).floor() + 74.0,
        w: 80.0,
        label: DONE_LABEL,
        enabled: true,
    }
}

pub fn hit_at(mouse_x: f32, mouse_y: f32, res: Scaled) -> Option<Hit> {
    let gx = mouse_x / res.factor;
    let gy = mouse_y / res.factor;
    if button::contains(&done_button(res), gx, gy) {
        return Some(Hit::Done);
    }
    None
}

pub fn background_tile(column: i32, row: i32) -> Block {
    let mut rand = JavaRandom::new(i64::from(1234 + column));
    rand.next_int();
    let depth = rand.next_int_bound(1 + row) + row / 2;

    if depth > 37 || row == 35 {
        return Block::bedrock;
    }
    if depth == 22 {
        return if rand.next_int_bound(2) == 0 {
            Block::ore_diamond
        } else {
            Block::ore_redstone
        };
    }
    if depth == 10 {
        return Block::ore_iron;
    }
    if depth == 8 {
        return Block::ore_coal;
    }
    if depth > 4 {
        return Block::stone;
    }
    if depth > 0 {
        return Block::dirt;
    }
    Block::sand
}

pub fn background_shade(row: i32) -> f32 {
    0.6 - row as f32 / 25.0 * 0.3
}

fn block_uv(block: Block) -> Uv {
    tile_uv(block.face_textures().get(Side::North))
}

/// The achievement table keeps its icons as `achievements.world.Id` (a block
/// or item discriminant); the stack icon renderer takes the inventory `Id`.
fn icon_stack(icon: achievements::world::Id) -> ItemStack {
    let numeric = match icon {
        achievements::world::Id::Block(block) => block as u8 as i16,
        achievements::world::Id::Item(item) => item as u16 as i16,
    };
    ItemStack {
        id: inventory::Id::from_numeric(numeric),
        count: 1,
        meta: 0,
    }
}

/// `rosebed-stats` keeps its own achievement shim; the two enums share the
/// stat-id base, so map through the stat id.
fn stat_achievement(id: achievements::Id) -> rosebed_stats::stats::achievements::Id {
    rosebed_stats::stats::achievements::from_stat_id(id.stat_id())
        .expect("the stats shim lists every achievement")
}

/// `text_wrap` takes its local `Font` trait; the real font crate cannot
/// implement it (both are foreign), so this borrow adapts one to the other.
struct WrapFont<'a>(&'a rosebed_font::font::Font);

impl text_wrap::Font for WrapFont<'_> {
    fn string_width(&self, text: &[u8]) -> u32 {
        self.0.string_width(text)
    }
}

pub fn achievement_at(
    mouse_x: f32,
    mouse_y: f32,
    res: Scaled,
    pan: [f64; 2],
) -> Option<achievements::Id> {
    let gx = mouse_x / res.factor;
    let gy = mouse_y / res.factor;
    let left = map_left(res);
    let top = map_top(res);
    if gx < left || gy < top || gx >= left + MAP_WIDTH || gy >= top + MAP_HEIGHT {
        return None;
    }

    for id in achievements::Id::ALL {
        let entry = id.def();
        let x = f64::from(entry.column) * f64::from(CELL) - pan[0];
        let y = f64::from(entry.row) * f64::from(CELL) - pan[1];
        if x < -f64::from(CELL) || y < -f64::from(CELL) || x > f64::from(MAP_WIDTH) || y > f64::from(MAP_HEIGHT) {
            continue;
        }

        let plate_x = left + x as f32;
        let plate_y = top + y as f32;
        if gx >= plate_x && gx <= plate_x + 22.0 && gy >= plate_y && gy <= plate_y + 22.0 {
            return Some(id);
        }
    }
    None
}

fn plate_uv(special: bool) -> Uv {
    gui::pixel_uv(
        if special { PLATE } else { 0.0 },
        202.0,
        PLATE,
        PLATE,
        TEXTURE_SIZE,
        TEXTURE_SIZE,
    )
}

fn window_uv() -> Uv {
    gui::pixel_uv(
        0.0,
        0.0,
        WINDOW_WIDTH,
        WINDOW_HEIGHT,
        TEXTURE_SIZE,
        TEXTURE_SIZE,
    )
}

fn plate_shade(unlocked: bool, reachable: bool, blink: bool) -> u8 {
    if unlocked {
        return 255;
    }
    if !reachable {
        return 76;
    }
    if blink { 204 } else { 153 }
}

pub fn blink_on(now_ms: f64) -> bool {
    let phase = now_ms.rem_euclid(600.0) / 600.0 * std::f64::consts::PI * 2.0;
    phase.sin() > 0.6
}

fn link_color(unlocked: bool, reachable: bool, now_ms: f64) -> [u8; 4] {
    if unlocked {
        return LINK_UNLOCKED;
    }
    if !reachable {
        return LINK_LOCKED;
    }
    let alpha: u8 = if blink_on(now_ms) { 255 } else { 130 };
    [LINK_OPEN[0], LINK_OPEN[1], LINK_OPEN[2], alpha]
}

fn name_color(reachable: bool, special: bool) -> [u8; 4] {
    if reachable {
        return if special { NAME_OPEN_SPECIAL } else { NAME_OPEN };
    }
    if special { NAME_LOCKED_SPECIAL } else { NAME_LOCKED }
}

fn append_line(
    mesh: &mut MeshBuilder,
    from: [f32; 2],
    to: [f32; 2],
    color: [u8; 4],
    res: Scaled,
) {
    let x = from[0].min(to[0]);
    let y = from[1].min(to[1]);
    let w = (to[0] - from[0]).abs().max(1.0);
    let h = (to[1] - from[1]).abs().max(1.0);
    gui::append_rect_color(mesh, x, y, w, h, gui::OPAQUE_TEXEL, color, res);
}

pub fn draw(
    gl: &mut dyn Gl,
    ui: gui::Ui,
    state: State,
    source: &Stats,
    partial: f32,
    now_ms: f64,
    inventory_key: &str,
) {
    let gx = ui.mouse_x / ui.res.factor;
    let gy = ui.mouse_y / ui.res.factor;
    let pan = state.view(partial);

    gui::begin_overlay(gl);

    gui::draw_backdrop(gl, ui, gui::Backdrop::Veil);

    let left = map_left(ui.res);
    let top = map_top(ui.res);
    let base_column = (pan[0] as i64 + 288).div_euclid(16) as i32;
    let base_row = (pan[1] as i64 + 288).div_euclid(16) as i32;
    let skip_x = (pan[0] as i64 + 288).rem_euclid(16) as f32;
    let skip_y = (pan[1] as i64 + 288).rem_euclid(16) as f32;

    gl.enable(SCISSOR_TEST);
    gl.scissor(
        (left * ui.res.factor) as i32,
        ((ui.res.ortho_height - top - MAP_HEIGHT) * ui.res.factor) as i32,
        (MAP_WIDTH * ui.res.factor) as i32,
        (MAP_HEIGHT * ui.res.factor) as i32,
    );

    let mut terrain = MeshBuilder::default();

    let mut down: i32 = 0;
    while down as f32 * TERRAIN_TILE - skip_y < MAP_HEIGHT {
        let row = base_row + down;
        let shade = (background_shade(row).clamp(0.0, 1.0) * 255.0) as u8;
        let mut across: i32 = 0;
        while across as f32 * TERRAIN_TILE - skip_x < MAP_WIDTH {
            let block = background_tile(base_column + across, row);
            gui::append_rect_color(
                &mut terrain,
                left + across as f32 * TERRAIN_TILE - skip_x,
                top + down as f32 * TERRAIN_TILE - skip_y,
                TERRAIN_TILE,
                TERRAIN_TILE,
                block_uv(block),
                [shade, shade, shade, 255],
                ui.res,
            );
            across += 1;
        }
        down += 1;
    }
    gui::draw_textured_mesh(gl, &terrain, &ui.shader, &ui.textures.terrain);

    let mut links = MeshBuilder::default();
    for id in achievements::Id::ALL {
        let entry = id.def();
        let Some(parent) = entry.parent else { continue };
        let parent_entry = parent.def();

        let x = (f64::from(entry.column) * f64::from(CELL) - pan[0] + 11.0) as f32;
        let y = (f64::from(entry.row) * f64::from(CELL) - pan[1] + 11.0) as f32;
        let px = (f64::from(parent_entry.column) * f64::from(CELL) - pan[0] + 11.0) as f32;
        let py = (f64::from(parent_entry.row) * f64::from(CELL) - pan[1] + 11.0) as f32;

        let color = link_color(
            source.has_achievement(stat_achievement(id)),
            source.can_unlock(stat_achievement(id)),
            now_ms,
        );
        append_line(
            &mut links,
            [left + x, top + y],
            [left + px, top + y],
            color,
            ui.res,
        );
        append_line(
            &mut links,
            [left + px, top + y],
            [left + px, top + py],
            color,
            ui.res,
        );
    }
    gui::draw_color_mesh(gl, &links, &ui.shader);

    let mut plates = MeshBuilder::default();
    let mut blocks = MeshBuilder::default();
    let mut items = MeshBuilder::default();
    let mut bars = MeshBuilder::default();
    let mut counts = MeshBuilder::default();

    let blink = blink_on(now_ms);
    for id in achievements::Id::ALL {
        let entry = id.def();
        let x = f64::from(entry.column) * f64::from(CELL) - pan[0];
        let y = f64::from(entry.row) * f64::from(CELL) - pan[1];
        if x < -f64::from(CELL) || y < -f64::from(CELL) || x > f64::from(MAP_WIDTH) || y > f64::from(MAP_HEIGHT) {
            continue;
        }

        let plate_x = left + x as f32;
        let plate_y = top + y as f32;
        let shade = plate_shade(
            source.has_achievement(stat_achievement(id)),
            source.can_unlock(stat_achievement(id)),
            blink,
        );
        gui::append_rect_color(
            &mut plates,
            plate_x - 2.0,
            plate_y - 2.0,
            PLATE,
            PLATE,
            plate_uv(entry.special),
            [shade, shade, shade, 255],
            ui.res,
        );

        let blocks_at = blocks.vertices.len();
        let items_at = items.vertices.len();
        gui::append_stack_icon(
            &mut blocks,
            &mut items,
            &mut bars,
            &mut counts,
            &ui.font,
            icon_stack(entry.icon),
            plate_x + ICON_INSET,
            plate_y + ICON_INSET,
            ui.res,
        );
        if !source.can_unlock(stat_achievement(id)) {
            blocks.scale_colors(blocks_at, LOCKED_ICON_SHADE);
            items.scale_colors(items_at, LOCKED_ICON_SHADE);
        }
    }
    gui::draw_textured_mesh(gl, &plates, &ui.shader, &ui.textures.achievement);
    gui::draw_textured_mesh(gl, &blocks, &ui.shader, &ui.textures.terrain);
    gui::draw_textured_mesh(gl, &items, &ui.shader, &ui.textures.items);

    gl.disable(SCISSOR_TEST);

    let mut frame = MeshBuilder::default();
    gui::append_rect(
        &mut frame,
        window_left(ui.res),
        window_top(ui.res),
        WINDOW_WIDTH,
        WINDOW_HEIGHT,
        window_uv(),
        ui.res,
    );
    gui::draw_textured_mesh(gl, &frame, &ui.shader, &ui.textures.achievement);

    let mut chrome = MeshBuilder::default();
    let mut text = MeshBuilder::default();
    button::append(
        &mut chrome,
        &mut text,
        &ui.font,
        done_button(ui.res),
        button::contains(&done_button(ui.res), gx, gy),
        ui.res,
    );
    gui::append_text_no_shadow(
        &mut text,
        &ui.font,
        TITLE.as_bytes(),
        window_left(ui.res) + 15.0,
        window_top(ui.res) + 5.0,
        TITLE_COLOR,
        ui.res,
    );
    gui::draw_textured_mesh(gl, &chrome, &ui.shader, &ui.textures.gui);
    gui::draw_textured_mesh(gl, &text, &ui.shader, &ui.font);

    if let Some(hovered) = achievement_at(ui.mouse_x, ui.mouse_y, ui.res, pan) {
        draw_tooltip(gl, ui, hovered, source, gx, gy, inventory_key);
    }

    gui::end_overlay(gl);
}

fn draw_tooltip(
    gl: &mut dyn Gl,
    ui: gui::Ui,
    id: achievements::Id,
    source: &Stats,
    gx: f32,
    gy: f32,
    inventory_key: &str,
) {
    let entry = id.def();
    let x = gx + 12.0;
    let y = gy - 4.0;
    let width = ui
        .font
        .string_width(entry.title.as_bytes())
        .max(TOOLTIP_MIN_WIDTH);
    let reachable = source.can_unlock(stat_achievement(id));
    let unlocked = source.has_achievement(stat_achievement(id));

    let mut described = [0u8; text_wrap::BUFFER_BYTES];
    let mut requires = [0u8; text_wrap::BUFFER_BYTES];
    let body: &str = if reachable {
        achievements::describe(&mut described, id, inventory_key)
    } else {
        achievements::requires_text(&mut requires, entry.parent.expect("locked achievements have a parent"))
    };

    let wrapped = text_wrap::wrap(&WrapFont(&ui.font), body.as_bytes(), width);
    let mut body_height = wrapped.height();
    if reachable && unlocked {
        body_height += 12.0;
    }

    let mut panel = MeshBuilder::default();
    let mut text = MeshBuilder::default();

    let box_width = (width + 6) as f32;
    gui::append_rect_color(
        &mut panel,
        x - 3.0,
        y - 3.0,
        box_width,
        body_height + 18.0,
        gui::OPAQUE_TEXEL,
        TOOLTIP_BACKGROUND,
        ui.res,
    );

    let body_color = if reachable {
        DESCRIPTION_COLOR
    } else {
        REQUIRES_COLOR
    };
    for index in 0..wrapped.count {
        let line_y = y + 12.0 + index as f32 * text_wrap::LINE_HEIGHT;
        gui::append_text_no_shadow(
            &mut text,
            &ui.font,
            wrapped.line(index),
            x,
            line_y,
            body_color,
            ui.res,
        );
    }
    if reachable && unlocked {
        gui::append_text_color(
            &mut text,
            &ui.font,
            achievements::TAKEN_BANNER.as_bytes(),
            x,
            y + body_height + 4.0,
            TAKEN_COLOR,
            ui.res,
        );
    }
    gui::append_text_color(
        &mut text,
        &ui.font,
        entry.title.as_bytes(),
        x,
        y,
        name_color(reachable, entry.special),
        ui.res,
    );

    gui::draw_color_mesh(gl, &panel, &ui.shader);
    gui::draw_textured_mesh(gl, &text, &ui.shader, &ui.font);
}

#[cfg(test)]
mod tests {
    use super::*;
    use rosebed_gui::gui::scaled_resolution;
    use rosebed_block::block::Block;

    #[test]
    fn the_pan_is_fenced_in_by_the_outermost_achievements() {
        assert_eq!(-136.0, pan_left());
        assert_eq!(-232.0, pan_top());
        assert_eq!(115.0, pan_right());
        assert_eq!(67.0, pan_bottom());

        let far = clamp_pan(9999.0, 9999.0);
        assert_eq!(pan_right() - 1.0, far[0]);
        assert_eq!(pan_bottom() - 1.0, far[1]);

        let near = clamp_pan(-9999.0, -9999.0);
        assert_eq!(pan_left(), near[0]);
        assert_eq!(pan_top(), near[1]);
    }

    #[test]
    fn the_map_eases_toward_its_target_and_then_snaps_the_last_stretch() {
        let mut state = State::default();
        state.target = [state.pan[0] + 100.0, state.pan[1]];
        let start = state.pan[0];

        state.tick();
        assert!((start + 85.0 - state.pan[0]).abs() < 1.0e-9);

        for _ in 0..40 {
            state.tick();
        }
        assert!((state.target[0] - state.pan[0]).abs() < 1.0e-9);
    }

    #[test]
    fn the_first_press_of_a_drag_only_takes_hold_it_does_not_move_the_map() {
        let res = scaled_resolution(640.0, 480.0, 1.0);
        let mut state = State::default();
        let inside_x = window_left(res) + 40.0;
        let inside_y = window_top(res) + 40.0;
        let before = state.target;

        state.drag(inside_x, inside_y, res, true);
        assert_eq!(before, state.target);

        state.drag(inside_x - 10.0, inside_y - 5.0, res, true);
        assert_eq!(before[0] + 10.0, state.target[0]);
        assert_eq!(before[1] + 5.0, state.target[1]);
    }

    #[test]
    fn releasing_the_mouse_lets_go_so_the_next_press_does_not_jump_the_map() {
        let res = scaled_resolution(640.0, 480.0, 1.0);
        let mut state = State::default();
        let inside_x = window_left(res) + 40.0;
        let inside_y = window_top(res) + 40.0;

        state.drag(inside_x, inside_y, res, true);
        state.drag(0.0, 0.0, res, false);
        let before = state.target;

        state.drag(inside_x + 60.0, inside_y + 60.0, res, true);
        assert_eq!(before, state.target);
    }

    #[test]
    fn taking_inventory_is_the_achievement_under_the_cursor_at_the_map_home_view() {
        let res = scaled_resolution(640.0, 480.0, 1.0);
        let state = State::default();
        let pan = state.view(1.0);

        let left = map_left(res) + (-pan[0]) as f32;
        let top = map_top(res) + (-pan[1]) as f32;

        assert_eq!(
            Some(achievements::Id::OpenInventory),
            achievement_at(left + 11.0, top + 11.0, res, pan)
        );
        assert_eq!(None, achievement_at(left + 11.0, top - 40.0, res, pan));
    }

    #[test]
    fn the_cave_behind_the_tree_is_stone_near_the_top_and_bedrock_at_the_bottom() {
        assert_eq!(Block::bedrock, background_tile(0, 60));
        assert_eq!(Block::bedrock, background_tile(7, 35));

        let mut seen_dirt = false;
        let mut seen_stone = false;
        for column in 0..64 {
            let tile = background_tile(column, 4);
            if tile == Block::dirt {
                seen_dirt = true;
            }
            if tile == Block::stone {
                seen_stone = true;
            }
        }
        assert!(seen_dirt);
        assert!(seen_stone);
    }

    fn argb(value: i32) -> [u8; 4] {
        let bits = value as u32;
        [
            (bits >> 16) as u8,
            (bits >> 8) as u8,
            bits as u8,
            (bits >> 24) as u8,
        ]
    }

    #[test]
    fn the_tooltip_and_link_colours_are_the_ints_gui_achievements_draws_with() {
        assert_eq!(argb(-6250336), DESCRIPTION_COLOR);
        assert_eq!(argb(-9416624), REQUIRES_COLOR);
        assert_eq!(argb(-7302913), TAKEN_COLOR);
        assert_eq!(argb(-1), NAME_OPEN);
        assert_eq!(argb(-128), NAME_OPEN_SPECIAL);
        assert_eq!(argb(-8355712), NAME_LOCKED);
        assert_eq!(argb(-8355776), NAME_LOCKED_SPECIAL);
        assert_eq!(argb(-9408400), LINK_UNLOCKED);
        assert_eq!(argb(-16777216), LINK_LOCKED);
        assert_eq!(argb(-1073741824), TOOLTIP_BACKGROUND);
        assert_eq!([0, 255, 0], LINK_OPEN);
    }
}
