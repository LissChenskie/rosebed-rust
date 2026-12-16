//! Port of `src/render/item_lighting.zig`.

use std::sync::LazyLock;

use rosebed_core::math::Mat4;

pub const AMBIENT: f32 = 0.4;
pub const DIFFUSE: f32 = 0.6;

pub fn normalized(v: [f32; 3]) -> [f32; 3] {
    let length = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt();
    [v[0] / length, v[1] / length, v[2] / length]
}

/// The two light directions, normalized once like the original's compile-time
/// constants.
static DIRECTIONS: LazyLock<[[f32; 3]; 2]> = LazyLock::new(|| {
    [
        normalized([0.2, 1.0, -0.7]),
        normalized([-0.2, 1.0, 0.7]),
    ]
});

pub fn shade(normal: [f32; 3]) -> f32 {
    let mut lit = AMBIENT;
    for direction in DIRECTIONS.iter() {
        let facing =
            normal[0] * direction[0] + normal[1] * direction[1] + normal[2] * direction[2];
        lit += DIFFUSE * facing.max(0.0);
    }
    lit
}

pub const UNROTATED: [[f32; 3]; 3] = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]];

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Lit {
    pub orient: [[f32; 3]; 3],
    pub material: [u8; 4],
}

impl Default for Lit {
    fn default() -> Self {
        Lit {
            orient: UNROTATED,
            material: [255, 255, 255, 255],
        }
    }
}

pub fn material(brightness: f32, tint: [f32; 3]) -> [u8; 4] {
    let mut color: [u8; 4] = [0, 0, 0, 255];
    for channel in 0..3 {
        color[channel] = (brightness * tint[channel] * 255.0).min(255.0) as u8;
    }
    color
}

pub fn orient_of(matrix: Mat4) -> [[f32; 3]; 3] {
    let mut orient = [[0.0f32; 3]; 3];
    for row in 0..3 {
        for col in 0..3 {
            orient[row][col] = matrix.m[col * 4 + row];
        }
    }
    orient
}

pub fn turned(orient: [[f32; 3]; 3], v: [f32; 3]) -> [f32; 3] {
    [
        orient[0][0] * v[0] + orient[0][1] * v[1] + orient[0][2] * v[2],
        orient[1][0] * v[0] + orient[1][1] * v[1] + orient[1][2] * v[2],
        orient[2][0] * v[0] + orient[2][1] * v[1] + orient[2][2] * v[2],
    ]
}

pub fn shaded(color: [u8; 4], amount: f32) -> [u8; 4] {
    let mut out = color;
    for channel in 0..3 {
        out[channel] = (f32::from(color[channel]) * amount).min(255.0) as u8;
    }
    out
}

pub fn face_color(lit: Lit, normal: [f32; 3]) -> [u8; 4] {
    shaded(lit.material, shade(normalized(turned(lit.orient, normal))))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn approx(expected: f32, actual: f32, eps: f32) {
        assert!(
            (expected - actual).abs() < eps,
            "expected {expected}, got {actual}"
        );
    }

    #[test]
    fn normalized_produces_a_unit_vector() {
        let n = normalized([3.0, 4.0, 0.0]);
        approx(0.6, n[0], 1.0e-6);
        approx(0.8, n[1], 1.0e-6);
        approx(0.0, n[2], 1.0e-6);
    }

    #[test]
    fn shade_never_drops_below_ambient_and_lights_the_up_face() {
        assert_eq!(AMBIENT, shade([0.0, -1.0, 0.0]));
        assert!(shade([0.0, 1.0, 0.0]) > AMBIENT);
    }

    #[test]
    fn material_truncates_and_clamps_to_a_byte() {
        assert_eq!([255, 127, 0, 255], material(1.0, [1.0, 0.5, 0.0]));
        assert_eq!([255, 255, 255, 255], material(2.0, [1.0, 1.0, 1.0]));
    }

    #[test]
    fn orient_of_reads_the_matrix_column_major_and_transposes_it() {
        let mut m = [0.0f32; 16];
        for (i, value) in m.iter_mut().enumerate() {
            *value = i as f32;
        }
        let orient = orient_of(Mat4 { m });

        for row in 0..3 {
            for col in 0..3 {
                assert_eq!((col * 4 + row) as f32, orient[row][col]);
            }
        }
    }

    #[test]
    fn turned_multiplies_each_row_by_the_vector() {
        let orient = [[1.0, 2.0, 3.0], [4.0, 5.0, 6.0], [7.0, 8.0, 9.0]];

        assert_eq!([1.0, 4.0, 7.0], turned(orient, [1.0, 0.0, 0.0]));
        assert_eq!([14.0, 32.0, 50.0], turned(orient, [1.0, 2.0, 3.0]));
    }

    #[test]
    fn shaded_scales_rgb_only_and_clamps() {
        assert_eq!([50, 100, 25, 128], shaded([100, 200, 50, 128], 0.5));
        assert_eq!([255, 255, 255, 255], shaded([200, 200, 200, 255], 2.0));
    }

    #[test]
    fn face_color_of_the_default_lit_is_white_from_above_and_dim_from_below() {
        let lit = Lit::default();
        assert_eq!(UNROTATED, lit.orient);
        assert_eq!([255, 255, 255, 255], lit.material);

        assert_eq!([255, 255, 255, 255], face_color(lit, [0.0, 1.0, 0.0]));
        assert_eq!([102, 102, 102, 255], face_color(lit, [0.0, -1.0, 0.0]));
    }
}
