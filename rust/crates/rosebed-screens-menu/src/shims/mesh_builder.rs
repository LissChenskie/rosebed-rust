//! PORT-STUB: minimal stand-in for `src/render/MeshBuilder.zig`.
//!
//! The full port lives in `rosebed-render-core`, which this crate is not
//! allowed to depend on yet; this keeps the subset the screens touch.

#[derive(Clone, Copy, Debug, Default, PartialEq)]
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

    pub fn scale_colors(&mut self, first_vertex: usize, factor: f32) {
        for vertex in &mut self.vertices[first_vertex..] {
            for channel in 0..3 {
                vertex.color[channel] = (f32::from(vertex.color[channel]) * factor) as u8;
            }
        }
    }
}
