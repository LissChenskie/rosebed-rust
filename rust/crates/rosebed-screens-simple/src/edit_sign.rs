//! Port of `src/render/screen/edit_sign.zig`.
//!
//! The sign editor: a turned preview of the sign board with the edited lines,
//! a blinking cursor on the active line and a Done button. The board and text
//! meshes are built in the block's own 3D space and then projected flat onto
//! the screen by [`project_since`].

#![allow(non_upper_case_globals)]

use std::f32::consts::PI;

use rosebed_render_core::mesh_builder::MeshBuilder;

use crate::shims::button::{self, Button};
use crate::shims::gl::Gl;
use crate::shims::gui::{self, Backdrop, Scaled, Ui};
use crate::shims::sign_render;
use crate::shims::world::sign::{self, Sign};
use crate::shims::world::{Block, BlockPos};

pub const title: &[u8] = b"Edit sign message:";
pub const title_y: f32 = 40.0;
pub const title_color: [u8; 4] = [255, 255, 255, 255];

pub const preview_scale: f32 = 93.75;
pub const preview_lift: f32 = -1.0625;
pub const preview_origin: [f32; 3] = [-0.5, -0.75, -0.5];
pub const blink_ticks: i32 = 6;

/// `edit_sign.Hit`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Hit {
    Done,
}

/// `edit_sign.State`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct State {
    pub pos: BlockPos,
    pub line: usize,
    pub counter: i32,
}

impl Default for State {
    fn default() -> State {
        State {
            pos: BlockPos::new(0, 0, 0),
            line: 0,
            counter: 0,
        }
    }
}

impl State {
    /// `State.tick`: `counter +%= 1`, i.e. wrapping.
    pub fn tick(&mut self) {
        self.counter = self.counter.wrapping_add(1);
    }

    /// `State.previousLine`.
    pub fn previous_line(&mut self) {
        self.line = (self.line + sign::line_count - 1) % sign::line_count;
    }

    /// `State.nextLine`.
    pub fn next_line(&mut self) {
        self.line = (self.line + 1) % sign::line_count;
    }

    /// `State.showsCursor`.
    pub fn shows_cursor(&self) -> bool {
        (self.counter / blink_ticks) % 2 == 0
    }
}

/// `edit_sign.doneButton`.
fn done_button(res: Scaled) -> Button<'static> {
    Button {
        x: (res.width / 2.0).floor() - 100.0,
        y: (res.height / 4.0).floor() + 120.0,
        w: 200.0,
        label: b"Done",
        enabled: true,
    }
}

/// `edit_sign.hitAt`.
pub fn hit_at(mouse_x: f32, mouse_y: f32, res: Scaled) -> Option<Hit> {
    let gx = mouse_x / res.factor;
    let gy = mouse_y / res.factor;
    if button::contains(&done_button(res), gx, gy) {
        return Some(Hit::Done);
    }
    None
}

/// `edit_sign.projectSince`: flatten the vertices appended since
/// `first_vertex` onto the screen, turning them by `angle` first.
fn project_since(mesh: &mut MeshBuilder, first_vertex: usize, angle: f32, res: Scaled) {
    let cos = angle.cos();
    let sin = angle.sin();
    let centre = (res.ortho_width / 2.0).floor();

    for vertex in &mut mesh.vertices[first_vertex..] {
        let lifted_y = vertex.y + preview_lift;
        let turned_x = vertex.x * cos + vertex.z * sin;
        let turned_z = -vertex.x * sin + vertex.z * cos;

        let screen_x = centre - turned_x * preview_scale;
        let screen_y = -lifted_y * preview_scale;
        let ndc = gui::to_ndc(screen_x, screen_y, res);
        vertex.x = ndc[0];
        vertex.y = ndc[1];
        vertex.z = turned_z * 0.001;
    }
}

/// `edit_sign.draw`.
///
/// `gl` stands in for the global `gl` bindings the original calls.
pub fn draw(
    gl: &mut dyn Gl,
    ui: Ui,
    state: State,
    id: Block,
    metadata: u8,
    sign: Sign,
) {
    let gx = ui.mouse_x / ui.res.factor;
    let gy = ui.mouse_y / ui.res.factor;

    gui::begin_overlay(gl);

    gui::draw_backdrop(gl, ui, Backdrop::Veil);

    let mut backgrounds = MeshBuilder::default();
    let mut text = MeshBuilder::default();

    let done = done_button(ui.res);
    button::append(
        &mut backgrounds,
        &mut text,
        &ui.font,
        &done,
        button::contains(&done, gx, gy),
        ui.res,
    );

    gui::append_centered_text(&mut text, &ui.font, title, title_y, title_color, ui.res);

    let turn = sign_render::block_angle(id, metadata) * PI / 180.0 + PI;

    let mut board = MeshBuilder::default();
    sign_render::append_board_at(
        &mut board,
        1.0,
        id,
        metadata,
        preview_origin[0],
        preview_origin[1],
        preview_origin[2],
    );
    project_since(&mut board, 0, turn, ui.res);

    let mut board_text = MeshBuilder::default();
    sign_render::append_text_at(
        &mut board_text,
        &ui.font,
        id,
        metadata,
        preview_origin[0],
        preview_origin[1],
        preview_origin[2],
        sign,
        if state.shows_cursor() {
            Some(state.line)
        } else {
            None
        },
    );
    project_since(&mut board_text, 0, turn, ui.res);

    gui::draw_textured_mesh(gl, &board, ui.shader, &ui.textures.sign);
    gui::draw_textured_mesh(gl, &board_text, ui.shader, &ui.font);
    gui::draw_textured_mesh(gl, &backgrounds, ui.shader, &ui.textures.gui);
    gui::draw_textured_mesh(gl, &text, ui.shader, &ui.font);

    gui::end_overlay(gl);
}

#[cfg(test)]
mod tests {
    use rosebed_render_core::mesh_builder::Vertex;

    use super::*;

    fn res() -> Scaled {
        Scaled {
            factor: 1.0,
            ortho_width: 320.0,
            ortho_height: 240.0,
            width: 320.0,
            height: 240.0,
        }
    }

    fn vertex(x: f32, y: f32, z: f32) -> Vertex {
        Vertex {
            x,
            y,
            z,
            u: 0.0,
            v: 0.0,
            color: [255, 255, 255, 255],
        }
    }

    #[test]
    fn the_edit_cursor_walks_the_four_lines_and_wraps_at_both_ends() {
        let mut state = State::default();
        assert_eq!(0, state.line);

        state.next_line();
        assert_eq!(1, state.line);

        state.previous_line();
        state.previous_line();
        assert_eq!(3, state.line);

        state.next_line();
        assert_eq!(0, state.line);
    }

    #[test]
    fn the_cursor_blinks_every_six_ticks_and_the_counter_wraps() {
        let mut state = State::default();
        assert!(state.shows_cursor());
        for _ in 0..blink_ticks {
            state.tick();
        }
        assert!(!state.shows_cursor());
        for _ in 0..blink_ticks {
            state.tick();
        }
        assert!(state.shows_cursor());

        state.counter = i32::MAX;
        state.tick();
        assert_eq!(i32::MIN, state.counter);
    }

    #[test]
    fn hit_at_only_covers_the_done_button() {
        // cx = 160, y = 60 + 120 = 180, w = 200.
        assert_eq!(Some(Hit::Done), hit_at(100.0, 190.0, res()));
        assert_eq!(None, hit_at(59.9, 190.0, res()));
        assert_eq!(None, hit_at(100.0, 200.0, res()));
    }

    #[test]
    fn project_since_only_touches_vertices_from_the_given_index() {
        let mut mesh = MeshBuilder::default();
        mesh.vertices.push(vertex(9.0, 9.0, 9.0));
        mesh.vertices.push(vertex(1.0, 1.0, 0.5));

        project_since(&mut mesh, 1, 0.0, res());

        // The first vertex is untouched.
        assert_eq!(vertex(9.0, 9.0, 9.0), mesh.vertices[0]);

        // centre = floor(320 / 2) = 160; lifted_y = 1 - 1.0625 = -0.0625;
        // screen_x = 160 - 1 * 93.75 = 66.25; screen_y = 0.0625 * 93.75.
        let expected_x = (66.25 / 320.0) * 2.0 - 1.0;
        let expected_y = 1.0 - (0.0625 * 93.75 / 240.0) * 2.0;
        let got = mesh.vertices[1];
        assert!((got.x - expected_x).abs() < 1.0e-6);
        assert!((got.y - expected_y).abs() < 1.0e-6);
        assert!((got.z - 0.5 * 0.001).abs() < 1.0e-9);
    }
}
