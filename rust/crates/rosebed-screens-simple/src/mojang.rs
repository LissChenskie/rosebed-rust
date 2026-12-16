//! Port of `src/render/screen/mojang.zig`.
//!
//! The Mojang splash shown before the title screen: a full-screen rectangle
//! stretched from one texel of the logo texture, the 256x256 logo centred on
//! top, drawn with depth testing off.

#![allow(non_upper_case_globals)]

use rosebed_render_core::mesh_builder::MeshBuilder;

use crate::shims::atlas::Uv;
use crate::shims::gl::{self, Gl};
use crate::shims::gui::{self, Ui};

pub const logo_size: f32 = 256.0;
pub const hold_ms: u64 = 1000;
const texture_size: f32 = 128.0;
const corner_texel: Uv = Uv {
    u0: 0.5 / texture_size,
    v0: 0.5 / texture_size,
    u1: 0.5 / texture_size,
    v1: 0.5 / texture_size,
};
const full_texture: Uv = Uv {
    u0: 0.0,
    v0: 0.0,
    u1: 1.0,
    v1: 1.0,
};

/// `mojang.draw`.
pub fn draw(gl: &mut dyn Gl, ui: Ui) {
    gl.disable(gl::DEPTH_TEST);

    let mut mesh = MeshBuilder::default();

    gui::append_rect(
        &mut mesh,
        0.0,
        0.0,
        ui.res.width,
        ui.res.height,
        corner_texel,
        ui.res,
    );
    let x = ((ui.res.width - logo_size) / 2.0).floor();
    let y = ((ui.res.height - logo_size) / 2.0).floor();
    gui::append_rect(&mut mesh, x, y, logo_size, logo_size, full_texture, ui.res);
    gui::draw_textured_mesh(gl, &mesh, ui.shader, &ui.textures.mojang);

    gl.enable(gl::DEPTH_TEST);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::shims::font::Font;
    use crate::shims::gui::{Scaled, Textures};
    use crate::shims::shader::Shader;

    #[derive(Default)]
    struct RecordingGl {
        calls: Vec<(&'static str, u32, u32)>,
    }

    impl Gl for RecordingGl {
        fn disable(&mut self, cap: u32) {
            self.calls.push(("disable", cap, 0));
        }

        fn enable(&mut self, cap: u32) {
            self.calls.push(("enable", cap, 0));
        }

        fn blend_func(&mut self, sfactor: u32, dfactor: u32) {
            self.calls.push(("blend_func", sfactor, dfactor));
        }

        fn active_texture(&mut self, texture: u32) {
            self.calls.push(("active_texture", texture, 0));
        }

        fn bind_texture(&mut self, target: u32, texture: u32) {
            self.calls.push(("bind_texture", target, texture));
        }
    }

    fn ui() -> Ui {
        Ui {
            shader: Shader::default(),
            textures: Textures::default(),
            font: Font::default(),
            mouse_x: 0.0,
            mouse_y: 0.0,
            res: Scaled {
                factor: 1.0,
                ortho_width: 320.0,
                ortho_height: 240.0,
                width: 320.0,
                height: 240.0,
            },
        }
    }

    #[test]
    fn draw_turns_depth_testing_off_and_back_on_around_the_logo() {
        let mut context = RecordingGl::default();

        draw(&mut context, ui());

        assert_eq!(
            vec![
                ("disable", gl::DEPTH_TEST, 0),
                ("active_texture", gl::TEXTURE0, 0),
                ("bind_texture", gl::TEXTURE_2D, 0),
                ("enable", gl::DEPTH_TEST, 0),
            ],
            context.calls
        );
    }
}
