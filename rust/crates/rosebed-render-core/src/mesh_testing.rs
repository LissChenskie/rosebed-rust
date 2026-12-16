//! Port of `src/render/mesh_testing.zig`: small helpers used by tests to
//! inspect the shading a mesh builder produced.

use crate::mesh_builder::MeshBuilder;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Shading {
    pub top: Option<u8>,
    pub bottom: Option<u8>,
}

/// Finds the light value on the highest and lowest horizontal faces of a
/// mesh. A face counts as horizontal only when all four corners share one
/// `y`.
pub fn horizontal_face_shading(mesh: &MeshBuilder) -> Shading {
    let mut found = Shading {
        top: None,
        bottom: None,
    };
    let mut highest: f32 = -f32::MAX;
    let mut lowest: f32 = f32::MAX;
    let mut face = 0;
    while face * 4 < mesh.vertices.len() {
        let corners = &mesh.vertices[face * 4..face * 4 + 4];
        if corners[1].y != corners[0].y
            || corners[2].y != corners[0].y
            || corners[3].y != corners[0].y
        {
            face += 1;
            continue;
        }
        if corners[0].y > highest {
            highest = corners[0].y;
            found.top = Some(corners[0].color[0]);
        }
        if corners[0].y < lowest {
            lowest = corners[0].y;
            found.bottom = Some(corners[0].color[0]);
        }
        face += 1;
    }
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    fn quad_at(mesh: &mut MeshBuilder, y: f32, color: [u8; 4]) {
        let positions = [
            [0.0, y, 0.0],
            [1.0, y, 0.0],
            [1.0, y, 1.0],
            [0.0, y, 1.0],
        ];
        mesh.quad(positions, [[0.0, 0.0]; 4], color);
    }

    #[test]
    fn picks_the_top_and_bottom_horizontal_faces_by_height() {
        let mut mesh = MeshBuilder::default();
        quad_at(&mut mesh, 2.0, [10, 0, 0, 255]);
        quad_at(&mut mesh, 5.0, [20, 0, 0, 255]);
        quad_at(&mut mesh, 1.0, [30, 0, 0, 255]);

        let shading = horizontal_face_shading(&mesh);
        assert_eq!(Some(20), shading.top);
        assert_eq!(Some(30), shading.bottom);
    }

    #[test]
    fn ignores_non_horizontal_faces() {
        let mut mesh = MeshBuilder::default();
        let positions = [
            [0.0, 0.0, 0.0],
            [1.0, 1.0, 0.0],
            [1.0, 2.0, 0.0],
            [0.0, 3.0, 0.0],
        ];
        mesh.quad(positions, [[0.0, 0.0]; 4], [9, 9, 9, 255]);

        let shading = horizontal_face_shading(&mesh);
        assert_eq!(None, shading.top);
        assert_eq!(None, shading.bottom);
    }

    #[test]
    fn an_empty_mesh_reports_no_shading() {
        let mesh = MeshBuilder::default();
        let shading = horizontal_face_shading(&mesh);
        assert_eq!(None, shading.top);
        assert_eq!(None, shading.bottom);
    }
}
