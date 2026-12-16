//! Port of `src/render/overlay.zig`.
//!
//! Draws one full-screen textured quad with blending on and depth testing off,
//! then restores the GL state. The original takes a `gpa` allocator, a
//! `Shader`, an `Atlas`, the quad's UVs, a color and whether depth writes stay
//! enabled; Rust collections own their memory, so the allocator is dropped.
//! The GL entry points and the `GpuMesh` upload are threaded in through the
//! [`Gl`] + [`GpuMeshBackend`] shims.

use rosebed_core::math::Mat4;

use crate::shims::{
    atlas::Atlas,
    gl::{self, Gl},
    gpu_mesh::{GpuMesh, GpuMeshBackend},
    mesh_builder::MeshBuilder,
    shader::{Shader, Uniform},
};

/// The Zig `identity` matrix: `Mat4::IDENTITY` is the same column-major array.
const IDENTITY: [f32; 16] = Mat4::IDENTITY.m;

/// `overlay.drawQuad`.
pub fn draw_quad<C>(
    ctx: &mut C,
    shader: &dyn Shader,
    texture: &dyn Atlas,
    uv: [[f32; 2]; 4],
    color: [u8; 4],
    depth_write: bool,
) where
    C: Gl + GpuMeshBackend,
{
    let mut mesh = MeshBuilder::default();
    mesh.quad(
        [
            [-1.0, -1.0, 0.0],
            [1.0, -1.0, 0.0],
            [1.0, 1.0, 0.0],
            [-1.0, 1.0, 0.0],
        ],
        uv,
        color,
    );

    let gpu = ctx.upload(&mesh);

    ctx.disable(gl::DEPTH_TEST);
    if !depth_write {
        ctx.depth_mask(gl::FALSE);
    }
    ctx.enable(gl::BLEND);
    ctx.blend_func(gl::SRC_ALPHA, gl::ONE_MINUS_SRC_ALPHA);

    shader.use_program();
    ctx.active_texture(gl::TEXTURE0);
    texture.bind();
    shader.set_int(Uniform::UAtlas, 0);
    shader.set_int(Uniform::UFogEnabled, 0);
    shader.set_int(Uniform::UAlphaTest, 0);
    shader.set_int(Uniform::UTextured, 1);
    shader.set_vec4(Uniform::UTint, [1.0, 1.0, 1.0, 1.0]);
    shader.set_mat4(Uniform::UViewProj, IDENTITY);
    gpu.draw();

    ctx.disable(gl::BLEND);
    if !depth_write {
        ctx.depth_mask(gl::TRUE);
    }
    ctx.enable(gl::DEPTH_TEST);

    // `defer gpu.deinit();` then `defer mesh.deinit(gpa);`, so in that order.
    gpu.deinit();
    mesh.deinit();
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::shims::mesh_builder::Vertex;
    use crate::test_support::{Call, MockAtlas, MockContext, MockShader};

    const UV: [[f32; 2]; 4] = [[0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 1.0]];
    const COLOR: [u8; 4] = [10, 20, 30, 40];

    fn quad_vertices() -> Vec<Vertex> {
        [
            [-1.0, -1.0, 0.0],
            [1.0, -1.0, 0.0],
            [1.0, 1.0, 0.0],
            [-1.0, 1.0, 0.0],
        ]
        .into_iter()
        .zip(UV)
        .map(|(p, uv)| Vertex {
            x: p[0],
            y: p[1],
            z: p[2],
            u: uv[0],
            v: uv[1],
            color: COLOR,
        })
        .collect()
    }

    #[test]
    fn draw_quad_uploads_the_full_screen_quad_and_issues_the_exact_gl_sequence() {
        let mut ctx = MockContext::default();
        let shader = MockShader {
            log: ctx.log.clone(),
        };
        let atlas = MockAtlas {
            log: ctx.log.clone(),
        };

        draw_quad(&mut ctx, &shader, &atlas, UV, COLOR, false);

        let expected = vec![
            Call::Upload {
                vertices: quad_vertices(),
                indices: vec![0, 1, 2, 0, 2, 3],
            },
            Call::Disable(gl::DEPTH_TEST),
            Call::DepthMask(gl::FALSE),
            Call::Enable(gl::BLEND),
            Call::BlendFunc(gl::SRC_ALPHA, gl::ONE_MINUS_SRC_ALPHA),
            Call::ShaderUse,
            Call::ActiveTexture(gl::TEXTURE0),
            Call::AtlasBind,
            Call::SetInt(Uniform::UAtlas, 0),
            Call::SetInt(Uniform::UFogEnabled, 0),
            Call::SetInt(Uniform::UAlphaTest, 0),
            Call::SetInt(Uniform::UTextured, 1),
            Call::SetVec4(Uniform::UTint, [1.0, 1.0, 1.0, 1.0]),
            Call::SetMat4(Uniform::UViewProj, IDENTITY),
            Call::Draw,
            Call::Disable(gl::BLEND),
            Call::DepthMask(gl::TRUE),
            Call::Enable(gl::DEPTH_TEST),
            Call::DeinitMesh,
        ];
        assert_eq!(expected, *ctx.log.borrow());
    }

    #[test]
    fn depth_write_leaves_the_depth_mask_untouched() {
        let mut ctx = MockContext::default();
        let shader = MockShader {
            log: ctx.log.clone(),
        };
        let atlas = MockAtlas {
            log: ctx.log.clone(),
        };

        draw_quad(&mut ctx, &shader, &atlas, UV, COLOR, true);

        let log = ctx.log.borrow();
        assert!(!log.iter().any(|call| matches!(call, Call::DepthMask(_))));
        assert!(log.contains(&Call::Disable(gl::DEPTH_TEST)));
        assert!(log.contains(&Call::Enable(gl::DEPTH_TEST)));
    }

    #[test]
    fn the_quad_is_drawn_before_the_state_is_restored() {
        let mut ctx = MockContext::default();
        let shader = MockShader {
            log: ctx.log.clone(),
        };
        let atlas = MockAtlas {
            log: ctx.log.clone(),
        };

        draw_quad(&mut ctx, &shader, &atlas, UV, COLOR, false);

        let log = ctx.log.borrow();
        let draw = log.iter().position(|call| *call == Call::Draw).unwrap();
        let restore_blend = log
            .iter()
            .position(|call| *call == Call::Disable(gl::BLEND))
            .unwrap();
        let deinit = log
            .iter()
            .position(|call| *call == Call::DeinitMesh)
            .unwrap();
        assert!(draw < restore_blend);
        assert!(restore_blend < deinit);
    }
}
