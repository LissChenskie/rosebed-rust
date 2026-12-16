// PORT-STUB: minimal local stand-in for `src/render/MeshBuilder.zig`.
//
// The full port lives in `rosebed-render-core`; this crate is standalone, so
// the vertex layout and the quad append the `gui` shim uses are duplicated
// here, mirroring the Zig original.

/// One mesh vertex: position, texture coordinate and RGBA color.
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

/// Growable vertex/index buffers. The Zig allocator argument is dropped: Rust
/// owns the backing storage.
#[derive(Debug, Default)]
pub struct MeshBuilder {
    pub vertices: Vec<Vertex>,
    pub indices: Vec<u32>,
}

impl MeshBuilder {
    /// Appends four vertices and two triangles with per-vertex colors.
    pub fn quad_shaded(
        &mut self,
        positions: [[f32; 3]; 4],
        uvs: [[f32; 2]; 4],
        colors: [[u8; 4]; 4],
    ) {
        self.vertices.reserve(4);
        self.indices.reserve(6);
        let base = u32::try_from(self.vertices.len()).expect("vertex count exceeds u32");
        for ((p, uv), color) in positions.into_iter().zip(uvs).zip(colors) {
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

    /// Appends four vertices and two triangles sharing one color.
    pub fn quad(&mut self, positions: [[f32; 3]; 4], uvs: [[f32; 2]; 4], color: [u8; 4]) {
        self.quad_shaded(positions, uvs, [color; 4]);
    }
}
