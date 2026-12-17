//! Port of `src/render/pumpkin_blur.zig`.
//!
//! Draws the carved-pumpkin blur texture over the screen when the player wears
//! a pumpkin on their head.

use rosebed_atlas::atlas::Atlas;
use rosebed_gl::Gl;
use rosebed_render_gl::shader::Shader;

use crate::overlay;

/// `pumpkin_blur.draw`.
pub fn draw(gl: &mut dyn Gl, shader: &Shader, texture: &Atlas) {
    overlay::draw_quad(
        gl,
        shader,
        texture,
        [[0.0, 1.0], [1.0, 1.0], [1.0, 0.0], [0.0, 0.0]],
        [255, 255, 255, 255],
        false,
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    use rosebed_gl::constants as gl;

    use crate::test_support::{Call, MockGl, mock_atlas, mock_shader, uploaded};

    #[test]
    fn the_blur_covers_the_whole_quad_flipped_vertically_and_fully_opaque() {
        let mut ctx = MockGl::default();
        let shader = mock_shader(&ctx.log);
        let atlas = mock_atlas();

        draw(&mut ctx, &shader, &atlas);

        let (vertices, indices) = uploaded(&ctx.log.borrow());
        let uvs: Vec<[f32; 2]> = vertices.iter().map(|vertex| [vertex.u, vertex.v]).collect();
        assert_eq!(vec![[0.0, 1.0], [1.0, 1.0], [1.0, 0.0], [0.0, 0.0]], uvs);
        assert!(
            vertices
                .iter()
                .all(|vertex| vertex.color == [255, 255, 255, 255])
        );
        assert_eq!(vec![0, 1, 2, 0, 2, 3], indices);

        // Like the portal overlay, it must not write depth.
        let log = ctx.log.borrow();
        assert!(log.contains(&Call::DepthMask(gl::FALSE)));
        assert!(log.contains(&Call::DepthMask(gl::TRUE)));
    }
}
