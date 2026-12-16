//! Port of `src/render/debug_overlay.zig`: the F3 debug text overlay.
//!
//! `gui` and `MeshBuilder` are not ported yet; the smallest stand-ins live in
//! [`crate::shim`] and are marked `PORT-STUB`. The fixed Zig buffers with
//! their `catch "..."` fallbacks become plain `format!` calls: every line for
//! the value ranges of these formats fits the buffer, so the fallback is
//! unreachable.

use crate::shim::gui;
use crate::shim::MeshBuilder;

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
pub fn draw(ui: gui::Ui, stats: Stats) -> Result<(), gui::GuiError> {
    gui::begin_overlay();

    let mut text = MeshBuilder::default();

    let version = format!(
        "Minecraft Beta 1.7.3 ({} fps, {} chunk updates)",
        stats.fps, stats.chunk_updates
    );
    gui::append_text_color(&mut text, &ui.font, &version, 2.0, 2.0, WHITE, ui.res)?;

    let renderers = format!(
        "C: {}/{}. F: 0, O: 0, E: 0",
        stats.renderers_rendered, stats.renderers_loaded
    );
    gui::append_text_color(&mut text, &ui.font, &renderers, 2.0, 12.0, WHITE, ui.res)?;

    let entities = format!(
        "E: {}/{}. B: 0, I: 0",
        stats.entities_rendered, stats.entities_total
    );
    gui::append_text_color(&mut text, &ui.font, &entities, 2.0, 22.0, WHITE, ui.res)?;

    let particles = format!("P: {}. T: All: {}", stats.particles, stats.entities_total);
    gui::append_text_color(&mut text, &ui.font, &particles, 2.0, 32.0, WHITE, ui.res)?;

    let cache = format!("ChunkCache: {}", stats.chunk_cache);
    gui::append_text_color(&mut text, &ui.font, &cache, 2.0, 42.0, WHITE, ui.res)?;

    let used = format!(
        "Used memory: {}% ({}MB) of {}MB",
        stats.used_memory * 100 / stats.max_memory.max(1),
        stats.used_memory / MEGABYTE,
        stats.max_memory / MEGABYTE,
    );
    let used_width: f32 = ui.font.string_width(&used) as f32;
    gui::append_text_color(
        &mut text,
        &ui.font,
        &used,
        ui.res.width - used_width - 2.0,
        2.0,
        GREY,
        ui.res,
    )?;

    let allocated = format!(
        "Allocated memory: {}% ({}MB)",
        stats.allocated_memory * 100 / stats.max_memory.max(1),
        stats.allocated_memory / MEGABYTE,
    );
    let allocated_width: f32 = ui.font.string_width(&allocated) as f32;
    gui::append_text_color(
        &mut text,
        &ui.font,
        &allocated,
        ui.res.width - allocated_width - 2.0,
        12.0,
        GREY,
        ui.res,
    )?;

    let x_line = format!("x: {}", decimal(stats.x));
    gui::append_text_color(&mut text, &ui.font, &x_line, 2.0, 64.0, GREY, ui.res)?;

    let y_line = format!("y: {}", decimal(stats.y));
    gui::append_text_color(&mut text, &ui.font, &y_line, 2.0, 72.0, GREY, ui.res)?;

    let z_line = format!("z: {}", decimal(stats.z));
    gui::append_text_color(&mut text, &ui.font, &z_line, 2.0, 80.0, GREY, ui.res)?;

    let f_line = format!("f: {}", facing(stats.yaw));
    gui::append_text_color(&mut text, &ui.font, &f_line, 2.0, 88.0, GREY, ui.res)?;

    gui::draw_textured_mesh(&text, ui.shader, &ui.font)?;

    gui::end_overlay();

    text.deinit();
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::shim::font::Font;
    use crate::shim::gui::Scaled;
    use crate::shim::Shader;

    /// A UI whose font advances every glyph by six pixels.
    fn ui(width: f32, height: f32) -> gui::Ui {
        let mut font = Font::default();
        font.char_width = [6; 256];
        gui::Ui {
            shader: Shader::default(),
            font,
            res: Scaled {
                factor: 1.0,
                ortho_width: width,
                ortho_height: height,
                width,
                height,
            },
        }
    }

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

    #[test]
    fn draw_lays_out_every_line_without_failing() {
        let stats = Stats {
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
        };
        assert_eq!(Ok(()), draw(ui(320.0, 240.0), stats));
    }

    #[test]
    fn draw_guards_the_memory_percentages_against_a_zero_budget() {
        let stats = Stats {
            max_memory: 0,
            used_memory: 0,
            allocated_memory: 0,
            ..Stats::default()
        };
        assert_eq!(Ok(()), draw(ui(320.0, 240.0), stats));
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
