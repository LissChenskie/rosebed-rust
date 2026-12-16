//! Port of `src/render/screen/loading.zig`.
//!
//! The progress screen: a dirt background, an optional progress bar and a
//! title/subtitle pair centred on the screen.

#![allow(non_upper_case_globals)]

use rosebed_render_core::mesh_builder::MeshBuilder;

use crate::shims::gl::Gl;
use crate::shims::gui::{self, Ui};

const text_color: [u8; 4] = [255, 255, 255, 255];
const bar_background: [u8; 4] = [128, 128, 128, 255];
const bar_fill: [u8; 4] = [128, 255, 128, 255];

pub const bar_width: f32 = 100.0;
pub const bar_height: f32 = 2.0;

/// `loading.draw`.
///
/// `gl` stands in for the global `gl` bindings the original calls.
pub fn draw(
    gl: &mut dyn Gl,
    ui: Ui,
    title: &[u8],
    subtitle: &[u8],
    progress: Option<i32>,
) {
    gui::begin_overlay(gl);

    gui::draw_dirt_background(gl, ui);

    let mut backgrounds = MeshBuilder::default();
    let mut text = MeshBuilder::default();

    let cx = (ui.res.width / 2.0).floor();
    let cy = (ui.res.height / 2.0).floor();

    if let Some(filled) = progress {
        let x = cx - bar_width / 2.0;
        let y = cy + 16.0;
        gui::append_rect_color(
            &mut backgrounds,
            x,
            y,
            bar_width,
            bar_height,
            gui::opaque_texel,
            bar_background,
            ui.res,
        );
        gui::append_rect_color(
            &mut backgrounds,
            x,
            y,
            filled as f32,
            bar_height,
            gui::opaque_texel,
            bar_fill,
            ui.res,
        );
        gui::draw_color_mesh(&backgrounds, ui.shader);
    }

    let title_width = ui.font.string_width(title) as f32;
    gui::append_text_color(
        &mut text,
        &ui.font,
        title,
        ((ui.res.width - title_width) / 2.0).floor(),
        cy - 4.0 - 16.0,
        text_color,
        ui.res,
    );

    let subtitle_width = ui.font.string_width(subtitle) as f32;
    gui::append_text_color(
        &mut text,
        &ui.font,
        subtitle,
        ((ui.res.width - subtitle_width) / 2.0).floor(),
        cy - 4.0 + 8.0,
        text_color,
        ui.res,
    );

    gui::draw_textured_mesh(gl, &text, ui.shader, &ui.font);

    gui::end_overlay(gl);
}
