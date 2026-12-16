//! Minimal local shims for the overlay modules' not-yet-ported dependencies.
//!
//! Every item here is extracted from the real Zig source it stands in for and
//! marked `PORT-STUB:`. They cover exactly what `overlay.zig`,
//! `portal_overlay.zig`, `pumpkin_blur.zig` and `underwater.zig` use, no more.
//! `Atlas`, `GpuMesh`, `Shader` and the GL entry points sit behind traits so a
//! real implementation can arrive with the Rust GL crate.

pub mod atlas {
    // PORT-STUB: minimal `Atlas` surface from `src/render/Atlas.zig`.

    /// `Atlas.tiles_per_row`.
    pub const TILES_PER_ROW: usize = 16;

    /// `Atlas.Uv`.
    #[derive(Clone, Copy, Debug, PartialEq)]
    pub struct Uv {
        pub u0: f32,
        pub v0: f32,
        pub u1: f32,
        pub v1: f32,
    }

    /// `Atlas.tileUv`.
    pub fn tile_uv(index: u8) -> Uv {
        let tile_size: f32 = 1.0 / TILES_PER_ROW as f32;
        let col: f32 = (index % (TILES_PER_ROW as u8)) as f32;
        let row: f32 = (index / (TILES_PER_ROW as u8)) as f32;
        Uv {
            u0: col * tile_size,
            v0: row * tile_size,
            u1: (col + 1.0) * tile_size,
            v1: (row + 1.0) * tile_size,
        }
    }

    /// The texture half of `Atlas`: binding it for a draw.
    pub trait Atlas {
        fn bind(&self);
    }
}

pub mod gl {
    // PORT-STUB: minimal `gl` surface, extracted from the generated OpenGL
    // bindings the Zig render code imports. Only the constants and entry
    // points the overlay modules call directly are included.

    /// `gl.int`: GLint.
    pub type Int = i32;
    /// `gl.@"enum"`: GLenum.
    pub type Enum = u32;
    /// `gl.boolean`: GLboolean.
    pub type Boolean = u8;

    pub const FALSE: Boolean = 0;
    pub const TRUE: Boolean = 1;

    pub const DEPTH_TEST: Enum = 0x0B71;
    pub const BLEND: Enum = 0x0BE2;
    pub const SRC_ALPHA: Enum = 0x0302;
    pub const ONE_MINUS_SRC_ALPHA: Enum = 0x0303;
    pub const TEXTURE0: Enum = 0x84C0;

    pub trait Gl {
        fn disable(&mut self, cap: Enum);
        fn enable(&mut self, cap: Enum);
        fn depth_mask(&mut self, flag: Boolean);
        fn blend_func(&mut self, sfactor: Enum, dfactor: Enum);
        fn active_texture(&mut self, texture: Enum);
    }
}

pub mod gpu_mesh {
    // PORT-STUB: minimal `GpuMesh` surface from `src/render/GpuMesh.zig`.

    use super::mesh_builder::MeshBuilder;

    /// An uploaded mesh. The real type owns a VAO, VBO and EBO.
    pub trait GpuMesh {
        fn draw(&self);
        fn deinit(self);
    }

    /// Stands in for `GpuMesh.upload` (and `uploadLines`): the GL side that
    /// turns a [`MeshBuilder`] into a [`GpuMesh`].
    pub trait GpuMeshBackend {
        type Mesh: GpuMesh;
        fn upload(&mut self, mesh: &MeshBuilder) -> Self::Mesh;
    }
}

pub mod mesh_builder {
    // PORT-STUB: minimal slice of `src/render/MeshBuilder.zig`, covering
    // exactly what `overlay.zig` uses: the vertex layout, `quad` and `deinit`.

    /// `MeshBuilder.Vertex`, in the original field order.
    #[repr(C)]
    #[derive(Clone, Copy, Debug, PartialEq)]
    pub struct Vertex {
        pub x: f32,
        pub y: f32,
        pub z: f32,
        pub u: f32,
        pub v: f32,
        pub color: [u8; 4],
    }

    #[derive(Debug, Default)]
    pub struct MeshBuilder {
        pub vertices: Vec<Vertex>,
        pub indices: Vec<u32>,
    }

    impl MeshBuilder {
        /// `MeshBuilder.quad` (which the original implements via `quadShaded`).
        pub fn quad(&mut self, positions: [[f32; 3]; 4], uvs: [[f32; 2]; 4], color: [u8; 4]) {
            let base = u32::try_from(self.vertices.len()).expect("vertex count exceeds u32");
            for (p, uv) in positions.into_iter().zip(uvs) {
                self.vertices.push(Vertex {
                    x: p[0],
                    y: p[1],
                    z: p[2],
                    u: uv[0],
                    v: uv[1],
                    color,
                });
            }
            self.indices
                .extend_from_slice(&[base, base + 1, base + 2, base, base + 2, base + 3]);
        }

        pub fn deinit(&mut self) {
            self.vertices = Vec::new();
            self.indices = Vec::new();
        }
    }
}

pub mod shader {
    // PORT-STUB: minimal `Shader` surface from `src/render/Shader.zig`.
    // `Uniform` keeps the original relative order but only the members the
    // overlay modules set; the full enum has thirteen.

    use super::gl;

    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub enum Uniform {
        UAlphaTest,
        UAtlas,
        UFogEnabled,
        UTextured,
        UTint,
        UViewProj,
    }

    pub trait Shader {
        fn use_program(&self);
        fn set_int(&self, name: Uniform, value: gl::Int);
        fn set_vec4(&self, name: Uniform, value: [f32; 4]);
        fn set_mat4(&self, name: Uniform, value: [f32; 16]);
    }
}

pub mod texture_fx {
    // PORT-STUB: minimal `TextureFx` surface from `src/render/TextureFx.zig`.

    /// `TextureFx.portal_tile`.
    pub const PORTAL_TILE: u8 = 14;
}
