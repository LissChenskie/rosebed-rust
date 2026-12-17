//! Port of `src/render/overlay.zig`.
//!
//! Draws one full-screen textured quad with blending on and depth testing off,
//! then restores the GL state. The original takes a `gpa` allocator, a
//! `Shader`, an `Atlas`, the quad's UVs, a color and whether depth writes stay
//! enabled; Rust collections own their memory, so the allocator is dropped.
//! The GL entry points come from [`rosebed_gl`] and the shader, atlas, mesh and
//! GPU-mesh types from the render crates.

use rosebed_atlas::atlas::Atlas;
use rosebed_chunk_renderer::gpu_mesh::GpuMesh;
use rosebed_core::math::Mat4;
use rosebed_gl::Gl;
use rosebed_gl::constants::{
    BLEND, DEPTH_TEST, FALSE, ONE_MINUS_SRC_ALPHA, SRC_ALPHA, TEXTURE0, TRUE,
};
use rosebed_render_core::mesh_builder::MeshBuilder;
use rosebed_render_gl::shader::{Shader, Uniform};

/// The Zig `identity` matrix: `Mat4::IDENTITY` is the same column-major array.
const IDENTITY: [f32; 16] = Mat4::IDENTITY.m;

/// `overlay.drawQuad`.
pub fn draw_quad(
    gl: &mut dyn Gl,
    shader: &Shader,
    texture: &Atlas,
    uv: [[f32; 2]; 4],
    color: [u8; 4],
    depth_write: bool,
) {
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

    let gpu = GpuMesh::upload(gl, &mesh);

    gl.disable(DEPTH_TEST);
    if !depth_write {
        gl.depth_mask(FALSE);
    }
    gl.enable(BLEND);
    gl.blend_func(SRC_ALPHA, ONE_MINUS_SRC_ALPHA);

    shader.use_program(gl);
    gl.active_texture(TEXTURE0);
    texture.bind(gl);
    shader.set_int(gl, Uniform::UAtlas, 0);
    shader.set_int(gl, Uniform::UFogEnabled, 0);
    shader.set_int(gl, Uniform::UAlphaTest, 0);
    shader.set_int(gl, Uniform::UTextured, 1);
    shader.set_vec4(gl, Uniform::UTint, [1.0, 1.0, 1.0, 1.0]);
    shader.set_mat4(gl, Uniform::UViewProj, IDENTITY);
    gpu.draw(gl);

    gl.disable(BLEND);
    if !depth_write {
        gl.depth_mask(TRUE);
    }
    gl.enable(DEPTH_TEST);

    // `defer gpu.deinit();` then `defer mesh.deinit(gpa);`, so in that order.
    gpu.deinit(gl);
    mesh.deinit();
}

#[cfg(test)]
mod tests {
    use super::*;
    use rosebed_gl::constants as gl;
    use rosebed_render_core::mesh_builder::Vertex;

    use crate::test_support::{Call, MockGl, mock_atlas, mock_shader};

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
        let mut ctx = MockGl::default();
        let shader = mock_shader(&ctx.log);
        let atlas = mock_atlas();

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
        let mut ctx = MockGl::default();
        let shader = mock_shader(&ctx.log);
        let atlas = mock_atlas();

        draw_quad(&mut ctx, &shader, &atlas, UV, COLOR, true);

        let log = ctx.log.borrow();
        assert!(!log.iter().any(|call| matches!(call, Call::DepthMask(_))));
        assert!(log.contains(&Call::Disable(gl::DEPTH_TEST)));
        assert!(log.contains(&Call::Enable(gl::DEPTH_TEST)));
    }

    #[test]
    fn the_quad_is_drawn_before_the_state_is_restored() {
        let mut ctx = MockGl::default();
        let shader = mock_shader(&ctx.log);
        let atlas = mock_atlas();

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
