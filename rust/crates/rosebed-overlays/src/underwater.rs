//! Port of `src/render/underwater.zig`.
//!
//! Draws the scrolling water texture over the screen while the camera is
//! submerged. The four-tile texture drifts with the view direction and is
//! tinted by the local brightness.

use rosebed_atlas::atlas::Atlas;
use rosebed_gl::Gl;
use rosebed_render_gl::shader::Shader;

use crate::clamp;
use crate::overlay;

/// `tiles` in the original: how many texture repeats fit on screen.
const TILES: f32 = 4.0;
/// `drift`: how many pixels of texture scroll per unit of view angle.
const DRIFT: f32 = 64.0;
/// `alpha`.
const ALPHA: u8 = 128;

/// `underwater.draw`.
pub fn draw(
    gl: &mut dyn Gl,
    shader: &Shader,
    texture: &Atlas,
    yaw: f32,
    pitch: f32,
    brightness: f32,
) {
    let u = -yaw / DRIFT;
    let v = pitch / DRIFT;
    let level: u8 = (clamp(brightness, 0.0, 1.0) * 255.0) as u8;

    overlay::draw_quad(
        gl,
        shader,
        texture,
        [
            [TILES + u, TILES + v],
            [u, TILES + v],
            [u, v],
            [TILES + u, v],
        ],
        [level, level, level, ALPHA],
        true,
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::{Call, MockGl, mock_atlas, mock_shader, uploaded};

    fn draw_vertices(yaw: f32, pitch: f32, brightness: f32) -> (Vec<[f32; 2]>, [u8; 4]) {
        let mut ctx = MockGl::default();
        let shader = mock_shader(&ctx.log);
        let atlas = mock_atlas();

        draw(&mut ctx, &shader, &atlas, yaw, pitch, brightness);

        let (vertices, _) = uploaded(&ctx.log.borrow());
        (
            vertices.iter().map(|vertex| [vertex.u, vertex.v]).collect(),
            vertices[0].color,
        )
    }

    #[test]
    fn the_texture_drifts_against_yaw_and_with_pitch() {
        // yaw = -64 gives u = 1, pitch = 64 gives v = 1.
        let (uvs, _) = draw_vertices(-64.0, 64.0, 1.0);
        assert_eq!(vec![[5.0, 5.0], [1.0, 5.0], [1.0, 1.0], [5.0, 1.0]], uvs);

        let (uvs, _) = draw_vertices(-32.0, -128.0, 1.0);
        assert_eq!(vec![[4.5, 2.0], [0.5, 2.0], [0.5, -2.0], [4.5, -2.0]], uvs);
    }

    #[test]
    fn brightness_becomes_the_grey_level_and_alpha_stays_half() {
        assert_eq!([127, 127, 127, 128], draw_vertices(0.0, 0.0, 0.5).1);
        assert_eq!([255, 255, 255, 128], draw_vertices(0.0, 0.0, 1.0).1);
        assert_eq!([255, 255, 255, 128], draw_vertices(0.0, 0.0, 9.0).1);
        assert_eq!([0, 0, 0, 128], draw_vertices(0.0, 0.0, -1.0).1);
    }

    #[test]
    fn depth_is_written_so_the_depth_mask_is_left_alone() {
        let mut ctx = MockGl::default();
        let shader = mock_shader(&ctx.log);
        let atlas = mock_atlas();

        draw(&mut ctx, &shader, &atlas, 0.0, 0.0, 1.0);

        let log = ctx.log.borrow();
        assert!(!log.iter().any(|call| matches!(call, Call::DepthMask(_))));
    }
}
