//! PORT-STUB: stand-ins for the not-yet-ported render modules these two debug
//! renderers talk to.
//!
//! Each item is the smallest slice of the real Zig module covering exactly
//! what `debug_overlay.zig` and `debug_graph.zig` use, with the signatures
//! taken from the Zig sources. Everything that would touch OpenGL is inert:
//! there is no GL context in a unit test.

pub mod gl {
    // PORT-STUB: the generated OpenGL bindings (`gl`) are external to the
    // port. Only the constants and entry points these files reach are
    // extracted, as no-ops.

    /// `gl.DEPTH_TEST`.
    pub const DEPTH_TEST: u32 = 0x0B71;
    /// `gl.BLEND`.
    pub const BLEND: u32 = 0x0BE2;
    /// `gl.SRC_ALPHA`.
    pub const SRC_ALPHA: u32 = 0x0302;
    /// `gl.ONE_MINUS_SRC_ALPHA`.
    pub const ONE_MINUS_SRC_ALPHA: u32 = 0x0303;

    pub fn disable(_cap: u32) {}

    pub fn enable(_cap: u32) {}

    pub fn blend_func(_sfactor: u32, _dfactor: u32) {}
}

pub mod font {
    // PORT-STUB: `Font` from `src/render/Font.zig` - only the glyph metrics
    // the text layout reads. `texture` is the raw GL handle; nothing is
    // uploaded here.

    #[derive(Clone, Copy, Debug)]
    pub struct Font {
        pub texture: u32,
        pub char_width: [u8; 256],
    }

    impl Default for Font {
        fn default() -> Self {
            Font {
                texture: 0,
                char_width: [0; 256],
            }
        }
    }

    impl Font {
        /// `Font.stringWidth`: the per-character advance widths summed.
        pub fn string_width(&self, text: &str) -> u32 {
            text.bytes()
                .map(|c| u32::from(self.char_width[usize::from(c)]))
                .sum()
        }
    }
}

pub mod shader {
    // PORT-STUB: `Shader` from `src/render/Shader.zig` - only the program
    // handle. The uniform setters live in the unported render-gl glue.

    #[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
    pub struct Shader {
        pub program: u32,
    }
}

pub mod mesh_builder {
    // PORT-STUB: `MeshBuilder` from `src/render/MeshBuilder.zig` - only the
    // vertex/index buffers and `quad`. The Zig allocator parameter is gone:
    // in Rust the `Vec`s own their allocation.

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
        /// `MeshBuilder.deinit`: releases the vertex and index buffers. The
        /// vectors free themselves on drop; this mirrors the explicit call.
        pub fn deinit(&mut self) {
            self.vertices = Vec::new();
            self.indices = Vec::new();
        }

        /// `MeshBuilder.quad`: four vertices, two triangles.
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
    }
}

pub mod gui {
    // PORT-STUB: `gui` from `src/render/gui.zig` - only the items the two
    // debug renderers touch. The GL-backed bodies are inert.

    use super::font::Font;
    use super::gl;
    use super::mesh_builder::MeshBuilder;
    use super::shader::Shader;

    /// `gui.Scaled`.
    #[derive(Clone, Copy, Debug, Default, PartialEq)]
    pub struct Scaled {
        pub factor: f32,
        pub ortho_width: f32,
        pub ortho_height: f32,
        pub width: f32,
        pub height: f32,
    }

    /// `gui.Ui`, reduced to the fields the debug renderers read. The Zig
    /// allocator has no Rust counterpart, and `textures`, `mouse_x` and
    /// `mouse_y` are unused here.
    #[derive(Clone, Copy, Debug, Default)]
    pub struct Ui {
        pub shader: Shader,
        pub font: Font,
        pub res: Scaled,
    }

    /// The `bind` both `Font` and `Atlas` offer in the original;
    /// `drawTexturedMesh` takes any texture (`anytype` in Zig).
    pub trait Texture {
        fn bind(&self);
    }

    impl Texture for Font {
        fn bind(&self) {
            // PORT-STUB: `gl.BindTexture` lives in the unported gl bindings.
            let _ = self.texture;
        }
    }

    /// PORT-STUB: `gui.zig`'s inferred error set is part of the unported
    /// module; the stand-ins here cannot fail.
    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub enum GuiError {}

    impl std::fmt::Display for GuiError {
        fn fmt(&self, _f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
            match *self {}
        }
    }

    impl std::error::Error for GuiError {}

    /// `gui.toNdc`.
    pub fn to_ndc(x: f32, y: f32, res: Scaled) -> [f32; 2] {
        [
            (x / res.ortho_width) * 2.0 - 1.0,
            1.0 - (y / res.ortho_height) * 2.0,
        ]
    }

    /// `gui.beginOverlay`.
    pub fn begin_overlay() {
        gl::disable(gl::DEPTH_TEST);
        gl::enable(gl::BLEND);
        gl::blend_func(gl::SRC_ALPHA, gl::ONE_MINUS_SRC_ALPHA);
    }

    /// `gui.endOverlay`.
    pub fn end_overlay() {
        gl::disable(gl::BLEND);
        gl::enable(gl::DEPTH_TEST);
    }

    /// `gui.appendTextColor`.
    pub fn append_text_color(
        _mesh: &mut MeshBuilder,
        _font: &Font,
        _text: &str,
        _x: f32,
        _y: f32,
        _color: [u8; 4],
        _res: Scaled,
    ) -> Result<(), GuiError> {
        // PORT-STUB: glyph quads need `Font.glyphUv` and the atlas UVs of the
        // unported gui module.
        Ok(())
    }

    /// `gui.drawTexturedMesh`.
    pub fn draw_textured_mesh<T: Texture>(
        mesh: &MeshBuilder,
        shader: Shader,
        texture: &T,
    ) -> Result<(), GuiError> {
        if mesh.vertices.is_empty() {
            return Ok(());
        }
        // PORT-STUB: the GPU upload and uniform setup are part of the
        // unported gl bindings.
        let _ = shader;
        texture.bind();
        Ok(())
    }

    /// `gui.drawColorMesh`.
    pub fn draw_color_mesh(mesh: &MeshBuilder, shader: Shader) -> Result<(), GuiError> {
        if mesh.vertices.is_empty() {
            return Ok(());
        }
        // PORT-STUB: the GPU upload and uniform setup are part of the
        // unported gl bindings.
        let _ = shader;
        Ok(())
    }
}

pub use mesh_builder::MeshBuilder;
pub use shader::Shader;
