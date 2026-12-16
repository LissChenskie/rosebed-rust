//! PORT-STUB: minimal local stand-in for `src/render/MeshBuilder.zig`.
//!
//! Extracted: the vertex layout and the two quad appenders the ported screens
//! fill their meshes with. The `origin` offset and the line helper are not
//! reached by these files and are left out.

/// One mesh vertex, laid out for direct upload: five `f32`s then four color
/// bytes. `repr(C)` keeps the declaration order the original struct has.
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
    pub fn new() -> MeshBuilder {
        MeshBuilder::default()
    }

    /// Frees the vertex and index buffers. Rust would normally just drop the
    /// builder; this exists to mirror the original's explicit teardown.
    pub fn deinit(&mut self) {
        self.vertices = Vec::new();
        self.indices = Vec::new();
    }

    pub fn quad_shaded(
        &mut self,
        positions: [[f32; 3]; 4],
        uvs: [[f32; 2]; 4],
        colors: [[u8; 4]; 4],
    ) {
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

    pub fn quad(&mut self, positions: [[f32; 3]; 4], uvs: [[f32; 2]; 4], color: [u8; 4]) {
        self.quad_shaded(positions, uvs, [color; 4]);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const FACE: [[f32; 3]; 4] = [
        [0.0, 0.0, 0.0],
        [1.0, 0.0, 0.0],
        [1.0, 1.0, 0.0],
        [0.0, 1.0, 0.0],
    ];
    const UV: [[f32; 2]; 4] = [[0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 1.0]];

    #[test]
    fn quad_appends_4_vertices_and_2_triangles() {
        let mut mesh = MeshBuilder::default();

        mesh.quad(FACE, UV, [255, 255, 255, 255]);

        assert_eq!(4, mesh.vertices.len());
        assert_eq!(6, mesh.indices.len());
        assert_eq!(&[0u32, 1, 2, 0, 2, 3], &mesh.indices[..]);
        assert_eq!(1.0f32, mesh.vertices[2].x);
    }

    #[test]
    fn a_second_quads_indices_offset_from_the_first_quads_vertex_count() {
        let mut mesh = MeshBuilder::default();

        mesh.quad(FACE, UV, [255, 255, 255, 255]);
        mesh.quad(FACE, UV, [255, 255, 255, 255]);

        assert_eq!(8, mesh.vertices.len());
        assert_eq!(&[0u32, 1, 2, 0, 2, 3, 4, 5, 6, 4, 6, 7], &mesh.indices[..]);
    }
}
