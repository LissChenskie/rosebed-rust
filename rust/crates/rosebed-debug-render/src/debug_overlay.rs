//! Port of `src/render/debug_overlay.zig`: the F3 debug text overlay.
//!
//! The text mesh is built and drawn through the real `rosebed-gui` port, and
//! the UI/font types are the workspace ones. The fixed Zig buffers with their
//! `catch "..."` fallbacks become plain `format!` calls: every line for the
//! value ranges of these formats fits the buffer, so the fallback is
//! unreachable.

use rosebed_gl::Gl;
use rosebed_gui::gui;
use rosebed_render_core::mesh_builder::MeshBuilder;

/// `white`.
const WHITE: [u8; 4] = [255, 255, 255, 255];
/// `grey`.
const GREY: [u8; 4] = [224, 224, 224, 255];
/// `megabyte`.
const MEGABYTE: u64 = 1024 * 1024;

/// `Stats`: the counters the overlay prints.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Stats {
    pub fps: u32,
    pub chunk_updates: u32,
    pub renderers_rendered: u32,
    pub renderers_loaded: u32,
    pub entities_rendered: u32,
    pub entities_total: u32,
    pub particles: u32,
    pub chunk_cache: u32,
    pub x: f64,
    pub y: f64,
    pub z: f64,
    pub yaw: f32,
    pub used_memory: u64,
    pub allocated_memory: u64,
    pub max_memory: u64,
}

/// `facing`: the compass quadrant for a yaw angle: 0 south, 1 west, 2 north,
/// 3 east. The `as i64` cast saturates where Zig's `@intFromFloat` would trap
/// on an out-of-range angle; a yaw is a normalized angle in practice.
pub fn facing(yaw: f32) -> u32 {
    let quarter: f64 = f64::from(yaw) * 4.0 / 360.0 + 0.5;
    (quarter.floor() as i64 & 3) as u32
}

/// Zig's `{d}` on a float prints `nan` for NaN where Rust's `Display` prints
/// `NaN`; every other value (`inf`, `-inf` and the shortest round-trip
/// decimal) agrees.
fn decimal(value: f64) -> String {
    if value.is_nan() {
        "nan".to_string()
    } else {
        value.to_string()
    }
}

/// `draw`: appends every debug line to one text mesh and renders it.
pub fn draw(gl: &mut dyn Gl, ui: gui::Ui, stats: Stats) {
    gui::begin_overlay(gl);

    let mut text = MeshBuilder::default();

    let version = format!(
        "Minecraft Beta 1.7.3 ({} fps, {} chunk updates)",
        stats.fps, stats.chunk_updates
    );
    gui::append_text_color(&mut text, &ui.font, version.as_bytes(), 2.0, 2.0, WHITE, ui.res);

    let renderers = format!(
        "C: {}/{}. F: 0, O: 0, E: 0",
        stats.renderers_rendered, stats.renderers_loaded
    );
    gui::append_text_color(&mut text, &ui.font, renderers.as_bytes(), 2.0, 12.0, WHITE, ui.res);

    let entities = format!(
        "E: {}/{}. B: 0, I: 0",
        stats.entities_rendered, stats.entities_total
    );
    gui::append_text_color(&mut text, &ui.font, entities.as_bytes(), 2.0, 22.0, WHITE, ui.res);

    let particles = format!("P: {}. T: All: {}", stats.particles, stats.entities_total);
    gui::append_text_color(&mut text, &ui.font, particles.as_bytes(), 2.0, 32.0, WHITE, ui.res);

    let cache = format!("ChunkCache: {}", stats.chunk_cache);
    gui::append_text_color(&mut text, &ui.font, cache.as_bytes(), 2.0, 42.0, WHITE, ui.res);

    let used = format!(
        "Used memory: {}% ({}MB) of {}MB",
        stats.used_memory * 100 / stats.max_memory.max(1),
        stats.used_memory / MEGABYTE,
        stats.max_memory / MEGABYTE,
    );
    let used_width: f32 = ui.font.string_width(used.as_bytes()) as f32;
    gui::append_text_color(
        &mut text,
        &ui.font,
        used.as_bytes(),
        ui.res.width - used_width - 2.0,
        2.0,
        GREY,
        ui.res,
    );

    let allocated = format!(
        "Allocated memory: {}% ({}MB)",
        stats.allocated_memory * 100 / stats.max_memory.max(1),
        stats.allocated_memory / MEGABYTE,
    );
    let allocated_width: f32 = ui.font.string_width(allocated.as_bytes()) as f32;
    gui::append_text_color(
        &mut text,
        &ui.font,
        allocated.as_bytes(),
        ui.res.width - allocated_width - 2.0,
        12.0,
        GREY,
        ui.res,
    );

    let x_line = format!("x: {}", decimal(stats.x));
    gui::append_text_color(&mut text, &ui.font, x_line.as_bytes(), 2.0, 64.0, GREY, ui.res);

    let y_line = format!("y: {}", decimal(stats.y));
    gui::append_text_color(&mut text, &ui.font, y_line.as_bytes(), 2.0, 72.0, GREY, ui.res);

    let z_line = format!("z: {}", decimal(stats.z));
    gui::append_text_color(&mut text, &ui.font, z_line.as_bytes(), 2.0, 80.0, GREY, ui.res);

    let f_line = format!("f: {}", facing(stats.yaw));
    gui::append_text_color(&mut text, &ui.font, f_line.as_bytes(), 2.0, 88.0, GREY, ui.res);

    gui::draw_textured_mesh(gl, &text, &ui.shader, &ui.font);

    gui::end_overlay(gl);

    text.deinit();
}

#[cfg(test)]
mod tests {
    use rosebed_gl::constants::{BLEND, DEPTH_TEST, ONE_MINUS_SRC_ALPHA, SRC_ALPHA};

    use super::*;
    use crate::test_support::{Call, MockGl, ui};

    #[test]
    fn facing_maps_a_yaw_to_the_four_compass_quadrants() {
        assert_eq!(0, facing(0.0));
        assert_eq!(1, facing(90.0));
        assert_eq!(2, facing(180.0));
        assert_eq!(3, facing(270.0));
    }

    #[test]
    fn facing_wraps_full_turns_and_negative_yaws() {
        assert_eq!(0, facing(360.0));
        assert_eq!(0, facing(720.0));
        assert_eq!(3, facing(-90.0));
        assert_eq!(2, facing(-180.0));
        assert_eq!(0, facing(-45.0));
    }

    #[test]
    fn facing_switches_halfway_through_each_quadrant() {
        assert_eq!(0, facing(44.9));
        assert_eq!(1, facing(45.0));
        assert_eq!(1, facing(134.9));
        assert_eq!(2, facing(135.0));
    }

    fn stats() -> Stats {
        Stats {
            fps: 60,
            chunk_updates: 3,
            renderers_rendered: 10,
            renderers_loaded: 12,
            entities_rendered: 5,
            entities_total: 7,
            particles: 2,
            chunk_cache: 42,
            x: 10.5,
            y: 64.0,
            z: -7.25,
            yaw: 90.0,
            used_memory: MEGABYTE / 2,
            allocated_memory: MEGABYTE,
            max_memory: 2 * MEGABYTE,
        }
    }

    #[test]
    fn draw_brackets_the_text_mesh_with_the_overlay_gl_state() {
        let mut gl = MockGl::default();

        draw(&mut gl, ui(320.0, 240.0), stats());

        assert_eq!(
            &[
                Call::Disable(DEPTH_TEST),
                Call::Enable(BLEND),
                Call::BlendFunc {
                    sfactor: SRC_ALPHA,
                    dfactor: ONE_MINUS_SRC_ALPHA,
                },
            ],
            &gl.calls[..3]
        );
        assert_eq!(Call::Disable(BLEND), gl.calls[gl.calls.len() - 2]);
        assert_eq!(Call::Enable(DEPTH_TEST), gl.calls[gl.calls.len() - 1]);
    }

    #[test]
    fn draw_binds_the_font_and_uploads_the_text_mesh() {
        let mut gl = MockGl::default();

        draw(&mut gl, ui(320.0, 240.0), stats());

        assert!(gl.calls.iter().any(|call| matches!(
            call,
            Call::BindTexture {
                target: _,
                texture: 0
            }
        )));
        assert!(
            gl.calls
                .iter()
                .any(|call| matches!(call, Call::DrawElements { .. }))
        );
    }

    #[test]
    fn draw_guards_the_memory_percentages_against_a_zero_budget() {
        let mut gl = MockGl::default();
        let stats = Stats {
            max_memory: 0,
            used_memory: 0,
            allocated_memory: 0,
            ..Stats::default()
        };

        draw(&mut gl, ui(320.0, 240.0), stats);

        assert_eq!(Call::Enable(DEPTH_TEST), gl.calls[gl.calls.len() - 1]);
    }

    #[test]
    fn decimal_matches_zigs_float_spelling() {
        assert_eq!("1.5", decimal(1.5));
        assert_eq!("10", decimal(10.0));
        assert_eq!("-0", decimal(-0.0));
        assert_eq!("inf", decimal(f64::INFINITY));
        assert_eq!("-inf", decimal(f64::NEG_INFINITY));
        assert_eq!("nan", decimal(f64::NAN));
    }
}
