//! Port of `src/render/portal_overlay.zig`.
//!
//! Draws the swirling portal texture over the screen while the player stands
//! in a nether portal, fading in with the portal progress.

use rosebed_atlas::atlas::{self, Atlas};
use rosebed_gl::Gl;
use rosebed_render_gl::shader::Shader;

use crate::clamp;
use crate::overlay;

// PORT-STUB: `TextureFx.portal_tile` is `PORTAL_TILE` in
// `rosebed_textures::texture_fx`, which is not a dependency of this crate
// (rosebed-textures pulls the whole texture loader in for one constant), so
// the value is repeated here. `rosebed-textures` keeps the same number.
const PORTAL_TILE: u8 = 14;

/// `portal_overlay.draw`.
pub fn draw(gl: &mut dyn Gl, shader: &Shader, terrain: &Atlas, progress: f32) {
    let mut strength = progress;
    if strength < 1.0 {
        strength *= strength;
        strength *= strength;
        strength = strength * 0.8 + 0.2;
    }

    let uv = atlas::tile_uv(PORTAL_TILE);
    overlay::draw_quad(
        gl,
        shader,
        terrain,
        [
            [uv.u0, uv.v1],
            [uv.u1, uv.v1],
            [uv.u1, uv.v0],
            [uv.u0, uv.v0],
        ],
        [255, 255, 255, (clamp(strength, 0.0, 1.0) * 255.0) as u8],
        false,
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::{MockGl, mock_atlas, mock_shader, uploaded};

    fn draw_alpha(progress: f32) -> u8 {
        let mut ctx = MockGl::default();
        let shader = mock_shader(&ctx.log);
        let atlas = mock_atlas();

        draw(&mut ctx, &shader, &atlas, progress);

        uploaded(&ctx.log.borrow()).0[0].color[3]
    }

    #[test]
    fn full_progress_is_a_fully_opaque_overlay() {
        assert_eq!(255, draw_alpha(1.0));
        assert_eq!(255, draw_alpha(2.0));
    }

    #[test]
    fn fading_progress_is_squared_twice_then_lifted_to_a_fifth() {
        // 0.5 -> 0.25 -> 0.0625 -> 0.25, so 0.25 * 255 truncates to 63.
        assert_eq!(63, draw_alpha(0.5));
        // 0.0 -> 0.0 -> 0.0 -> 0.2, so 51.
        assert_eq!(51, draw_alpha(0.0));
        // A negative progress squares up to full strength.
        assert_eq!(255, draw_alpha(-1.0));
    }

    #[test]
    fn the_portal_tile_is_drawn_upside_down_with_opaque_white() {
        let mut ctx = MockGl::default();
        let shader = mock_shader(&ctx.log);
        let atlas = mock_atlas();

        draw(&mut ctx, &shader, &atlas, 1.0);

        let (vertices, _) = uploaded(&ctx.log.borrow());
        let uv = atlas::tile_uv(PORTAL_TILE);
        let expected = [
            [uv.u0, uv.v1],
            [uv.u1, uv.v1],
            [uv.u1, uv.v0],
            [uv.u0, uv.v0],
        ];
        for (vertex, expected) in vertices.iter().zip(expected) {
            assert_eq!(expected, [vertex.u, vertex.v]);
            assert_eq!([255, 255, 255], vertex.color[..3]);
        }
    }
}
