//! Port of `src/render/pumpkin_blur.zig`.
//!
//! Draws the carved-pumpkin blur texture over the screen when the player wears
//! a pumpkin on their head.

use crate::overlay;
use crate::shims::{atlas::Atlas, gl::Gl, gpu_mesh::GpuMeshBackend, shader::Shader};

/// `pumpkin_blur.draw`.
pub fn draw<C>(ctx: &mut C, shader: &dyn Shader, texture: &dyn Atlas)
where
    C: Gl + GpuMeshBackend,
{
    overlay::draw_quad(
        ctx,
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
    use crate::test_support::{Call, MockAtlas, MockContext, MockShader, uploaded};

    #[test]
    fn the_blur_covers_the_whole_quad_flipped_vertically_and_fully_opaque() {
        let mut ctx = MockContext::default();
        let shader = MockShader {
            log: ctx.log.clone(),
        };
        let atlas = MockAtlas {
            log: ctx.log.clone(),
        };

        draw(&mut ctx, &shader, &atlas);

        let (vertices, indices) = uploaded(&ctx.log.borrow());
        let uvs: Vec<[f32; 2]> = vertices.iter().map(|vertex| [vertex.u, vertex.v]).collect();
        assert_eq!(
            vec![[0.0, 1.0], [1.0, 1.0], [1.0, 0.0], [0.0, 0.0]],
            uvs
        );
        assert!(vertices.iter().all(|vertex| vertex.color == [255, 255, 255, 255]));
        assert_eq!(vec![0, 1, 2, 0, 2, 3], indices);

        // Like the portal overlay, it must not write depth.
        let log = ctx.log.borrow();
        assert!(log.contains(&Call::DepthMask(crate::shims::gl::FALSE)));
        assert!(log.contains(&Call::DepthMask(crate::shims::gl::TRUE)));
    }
}
