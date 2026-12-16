//! Port of `src/render/MeshBuilder.zig`.

use rosebed_core::math::Vec3;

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

#[derive(Debug)]
pub struct MeshBuilder {
    pub vertices: Vec<Vertex>,
    pub indices: Vec<u32>,
    pub origin: Vec3,
}

impl Default for MeshBuilder {
    fn default() -> Self {
        MeshBuilder {
            vertices: Vec::new(),
            indices: Vec::new(),
            origin: Vec3::ZERO,
        }
    }
}

impl MeshBuilder {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn local(&self, x: f64, y: f64, z: f64) -> [f32; 3] {
        [
            (x - self.origin.x) as f32,
            (y - self.origin.y) as f32,
            (z - self.origin.z) as f32,
        ]
    }

    pub fn local_at(&self, at: Vec3) -> [f32; 3] {
        self.local(at.x, at.y, at.z)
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

    pub fn clear_retaining_capacity(&mut self) {
        self.vertices.clear();
        self.indices.clear();
    }

    pub fn scale_colors(&mut self, first_vertex: usize, factor: f32) {
        for vertex in &mut self.vertices[first_vertex..] {
            for channel in 0..3 {
                // `@intFromFloat` truncates; `as` does the same for the
                // in-range values the original produces.
                vertex.color[channel] = (f32::from(vertex.color[channel]) * factor) as u8;
            }
        }
    }

    pub fn paint_colors(&mut self, first_vertex: usize, color: [u8; 4]) {
        for vertex in &mut self.vertices[first_vertex..] {
            vertex.color = color;
        }
    }

    pub fn line(&mut self, from: [f32; 3], to: [f32; 3], color: [u8; 4]) {
        let base = u32::try_from(self.vertices.len()).expect("vertex count exceeds u32");
        for p in [from, to] {
            self.vertices.push(Vertex {
                x: p[0],
                y: p[1],
                z: p[2],
                u: 0.0,
                v: 0.0,
                color,
            });
        }
        self.indices.extend_from_slice(&[base, base + 1]);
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
        assert_eq!(
            &[0u32, 1, 2, 0, 2, 3, 4, 5, 6, 4, 6, 7],
            &mesh.indices[..]
        );
    }

    #[test]
    fn vertex_layout_is_five_floats_then_four_color_bytes() {
        use std::mem::{offset_of, size_of};

        assert_eq!(24, size_of::<Vertex>());
        assert_eq!(0, offset_of!(Vertex, x));
        assert_eq!(4, offset_of!(Vertex, y));
        assert_eq!(8, offset_of!(Vertex, z));
        assert_eq!(12, offset_of!(Vertex, u));
        assert_eq!(16, offset_of!(Vertex, v));
        assert_eq!(20, offset_of!(Vertex, color));
    }

    #[test]
    fn local_subtracts_the_origin_in_f64_before_narrowing() {
        let mesh = MeshBuilder {
            origin: Vec3::new(0.1, 0.0, 0.0),
            ..Default::default()
        };

        assert_eq!((0.3f64 - 0.1f64) as f32, mesh.local(0.3, 0.0, 0.0)[0]);
        // The subtraction really is done before the cast: in f32 it would differ.
        assert_ne!(0.3f32 - 0.1f32, mesh.local(0.3, 0.0, 0.0)[0]);
    }

    #[test]
    fn scale_colors_scales_rgb_only_and_truncates() {
        let mut mesh = MeshBuilder::default();
        mesh.quad(FACE, UV, [200, 100, 50, 128]);
        mesh.quad(FACE, UV, [200, 100, 50, 128]);

        mesh.scale_colors(4, 0.5);

        assert_eq!([200, 100, 50, 128], mesh.vertices[3].color);
        assert_eq!([100, 50, 25, 128], mesh.vertices[4].color);
    }

    #[test]
    fn line_appends_two_vertices_with_zero_uvs_and_a_single_edge() {
        let mut mesh = MeshBuilder::default();

        mesh.line([1.0, 2.0, 3.0], [4.0, 5.0, 6.0], [7, 8, 9, 10]);

        assert_eq!(2, mesh.vertices.len());
        assert_eq!(
            Vertex {
                x: 1.0,
                y: 2.0,
                z: 3.0,
                u: 0.0,
                v: 0.0,
                color: [7, 8, 9, 10],
            },
            mesh.vertices[0]
        );
        assert_eq!(
            [4.0, 5.0, 6.0],
            [mesh.vertices[1].x, mesh.vertices[1].y, mesh.vertices[1].z]
        );
        assert_eq!(&[0u32, 1], &mesh.indices[..]);
    }
}
