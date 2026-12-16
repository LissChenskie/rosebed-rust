//! Port of `src/math/Mat4.zig`.
//!
//! Column-major storage, like the original: `m[col * 4 + row]`.

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Mat4 {
    pub m: [f32; 16],
}

impl Mat4 {
    pub const IDENTITY: Mat4 = Mat4 {
        m: [
            1.0, 0.0, 0.0, 0.0, //
            0.0, 1.0, 0.0, 0.0, //
            0.0, 0.0, 1.0, 0.0, //
            0.0, 0.0, 0.0, 1.0,
        ],
    };

    fn column(&self, index: usize) -> [f32; 4] {
        [
            self.m[index * 4],
            self.m[index * 4 + 1],
            self.m[index * 4 + 2],
            self.m[index * 4 + 3],
        ]
    }

    /// `weights[0] * col0 + weights[1] * col1 + ...`, accumulated in order so
    /// float rounding matches the reference.
    fn combine(&self, weights: [f32; 4]) -> [f32; 4] {
        let mut acc = [0.0f32; 4];
        for col in 0..4 {
            let c = self.column(col);
            let w = weights[col];
            for row in 0..4 {
                acc[row] += c[row] * w;
            }
        }
        acc
    }

    pub fn mul(self, other: Mat4) -> Mat4 {
        let mut r = [0.0f32; 16];
        for col in 0..4 {
            let combined = self.combine(other.column(col));
            r[col * 4..col * 4 + 4].copy_from_slice(&combined);
        }
        Mat4 { m: r }
    }

    pub fn perspective(fov_y_radians: f32, aspect: f32, near: f32, far: f32) -> Mat4 {
        let f = 1.0 / (fov_y_radians / 2.0).tan();
        let mut m = [0.0f32; 16];
        m[0] = f / aspect;
        m[5] = f;
        m[10] = (far + near) / (near - far);
        m[11] = -1.0;
        m[14] = (2.0 * far * near) / (near - far);
        Mat4 { m }
    }

    pub fn rotation_x(radians: f32) -> Mat4 {
        let c = radians.cos();
        let s = radians.sin();
        Mat4 {
            m: [
                1.0, 0.0, 0.0, 0.0, //
                0.0, c, s, 0.0, //
                0.0, -s, c, 0.0, //
                0.0, 0.0, 0.0, 1.0,
            ],
        }
    }

    pub fn rotation_y(radians: f32) -> Mat4 {
        let c = radians.cos();
        let s = radians.sin();
        Mat4 {
            m: [
                c, 0.0, -s, 0.0, //
                0.0, 1.0, 0.0, 0.0, //
                s, 0.0, c, 0.0, //
                0.0, 0.0, 0.0, 1.0,
            ],
        }
    }

    pub fn rotation_z(radians: f32) -> Mat4 {
        let c = radians.cos();
        let s = radians.sin();
        Mat4 {
            m: [
                c, s, 0.0, 0.0, //
                -s, c, 0.0, 0.0, //
                0.0, 0.0, 1.0, 0.0, //
                0.0, 0.0, 0.0, 1.0,
            ],
        }
    }

    pub fn rotation_axis(axis_x: f32, axis_y: f32, axis_z: f32, radians: f32) -> Mat4 {
        let length = (axis_x * axis_x + axis_y * axis_y + axis_z * axis_z).sqrt();
        if length == 0.0 {
            return Mat4::IDENTITY;
        }

        let x = axis_x / length;
        let y = axis_y / length;
        let z = axis_z / length;
        let c = radians.cos();
        let s = radians.sin();
        let t = 1.0 - c;

        Mat4 {
            m: [
                t * x * x + c,
                t * x * y + s * z,
                t * x * z - s * y,
                0.0,
                t * x * y - s * z,
                t * y * y + c,
                t * y * z + s * x,
                0.0,
                t * x * z + s * y,
                t * y * z - s * x,
                t * z * z + c,
                0.0,
                0.0,
                0.0,
                0.0,
                1.0,
            ],
        }
    }

    pub fn scale(x: f32, y: f32, z: f32) -> Mat4 {
        Mat4 {
            m: [
                x, 0.0, 0.0, 0.0, //
                0.0, y, 0.0, 0.0, //
                0.0, 0.0, z, 0.0, //
                0.0, 0.0, 0.0, 1.0,
            ],
        }
    }

    pub fn translation(x: f32, y: f32, z: f32) -> Mat4 {
        let mut m = Mat4::IDENTITY;
        m.m[12] = x;
        m.m[13] = y;
        m.m[14] = z;
        m
    }

    pub fn transform(&self, v: [f32; 4]) -> [f32; 4] {
        self.combine(v)
    }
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
    fn rotation_x_turns_positive_y_toward_positive_z() {
        let r = Mat4::rotation_x(std::f32::consts::FRAC_PI_2).transform([0.0, 1.0, 0.0, 0.0]);
        approx(0.0, r[0], 1.0e-6);
        approx(0.0, r[1], 1.0e-6);
        approx(1.0, r[2], 1.0e-6);
    }

    #[test]
    fn rotation_y_turns_positive_z_toward_positive_x() {
        let r = Mat4::rotation_y(std::f32::consts::FRAC_PI_2).transform([0.0, 0.0, 1.0, 0.0]);
        approx(1.0, r[0], 1.0e-6);
        approx(0.0, r[1], 1.0e-6);
        approx(0.0, r[2], 1.0e-6);
    }

    #[test]
    fn rotation_z_turns_positive_x_toward_positive_y() {
        let r = Mat4::rotation_z(std::f32::consts::FRAC_PI_2).transform([1.0, 0.0, 0.0, 0.0]);
        approx(0.0, r[0], 1.0e-6);
        approx(1.0, r[1], 1.0e-6);
        approx(0.0, r[2], 1.0e-6);
    }

    #[test]
    fn a_zero_rotation_is_the_identity() {
        assert_eq!(Mat4::IDENTITY.m, Mat4::rotation_x(0.0).m);
        assert_eq!(Mat4::IDENTITY.m, Mat4::rotation_y(0.0).m);
        assert_eq!(Mat4::IDENTITY.m, Mat4::rotation_z(0.0).m);
    }

    #[test]
    fn identity_composed_with_itself_is_still_identity() {
        let r = Mat4::IDENTITY.mul(Mat4::IDENTITY);
        assert_eq!(Mat4::IDENTITY.m, r.m);
    }

    #[test]
    fn perspectives_diagonal_terms_match_the_standard_formula() {
        let fov: f32 = std::f32::consts::FRAC_PI_2;
        let p = Mat4::perspective(fov, 1.5, 0.1, 100.0);
        let expected_f = 1.0 / (fov / 2.0).tan();
        approx(expected_f / 1.5, p.m[0], 1.0e-5);
        approx(expected_f, p.m[5], 1.0e-5);
        approx(-1.0, p.m[11], 1.0e-6);
    }

    #[test]
    fn an_axis_rotation_matches_the_cardinal_ones_it_generalises() {
        let angle: f32 = 0.7;
        let about_x = Mat4::rotation_axis(1.0, 0.0, 0.0, angle);
        let about_y = Mat4::rotation_axis(0.0, 1.0, 0.0, angle);
        let about_z = Mat4::rotation_axis(0.0, 0.0, 1.0, angle);

        for i in 0..16 {
            approx(Mat4::rotation_x(angle).m[i], about_x.m[i], 1.0e-6);
            approx(Mat4::rotation_y(angle).m[i], about_y.m[i], 1.0e-6);
            approx(Mat4::rotation_z(angle).m[i], about_z.m[i], 1.0e-6);
        }
    }

    #[test]
    fn an_axis_rotation_normalises_the_axis_it_is_handed_and_ignores_a_zero_one() {
        let unit = Mat4::rotation_axis(0.0, 1.0, 1.0, 0.5);
        let scaled = Mat4::rotation_axis(0.0, 4.0, 4.0, 0.5);
        for i in 0..16 {
            approx(unit.m[i], scaled.m[i], 1.0e-6);
        }

        assert_eq!(Mat4::IDENTITY.m, Mat4::rotation_axis(0.0, 0.0, 0.0, 0.5).m);
    }

    #[test]
    fn an_axis_rotation_keeps_the_axis_itself_fixed() {
        let spun = Mat4::rotation_axis(0.0, 1.0, 1.0, 1.3);
        let along = spun.transform([0.0, 1.0, 1.0, 0.0]);

        approx(0.0, along[0], 1.0e-6);
        approx(1.0, along[1], 1.0e-6);
        approx(1.0, along[2], 1.0e-6);
    }

    #[test]
    fn mul_matches_a_hand_computed_product() {
        let a = Mat4 {
            m: [
                0.1, 0.5, 0.9, 1.3, //
                0.2, 0.6, 1.0, 1.4, //
                0.3, 0.7, 1.1, 1.5, //
                0.4, 0.8, 1.2, 1.6,
            ],
        };
        let b = Mat4 {
            m: [
                1.7, 2.1, 2.5, 2.9, //
                1.8, 2.2, 2.6, 3.0, //
                1.9, 2.3, 2.7, 3.1, //
                2.0, 2.4, 2.8, 3.2,
            ],
        };
        let expected: [f32; 16] = [
            2.5, 6.18, 9.86, 13.54, //
            2.6, 6.44, 10.28, 14.12, //
            2.7, 6.70, 10.70, 14.70, //
            2.8, 6.96, 11.12, 15.28,
        ];

        let c = a.mul(b);
        for i in 0..16 {
            approx(expected[i], c.m[i], 1.0e-4);
        }
    }

    #[test]
    fn mul_composes_transforms_right_to_left() {
        let a = Mat4::rotation_z(0.6);
        let b = Mat4::translation(2.0, -3.0, 5.0);
        let v = [1.0, 2.0, 3.0, 1.0];

        let combined = a.mul(b).transform(v);
        let stepwise = a.transform(b.transform(v));
        for i in 0..4 {
            approx(stepwise[i], combined[i], 1.0e-5);
        }
    }

    #[test]
    fn identity_is_a_unit_on_both_sides_of_mul() {
        let m = Mat4::rotation_y(0.4).mul(Mat4::translation(1.0, 2.0, 3.0));
        for i in 0..16 {
            approx(m.m[i], Mat4::IDENTITY.mul(m).m[i], 1.0e-6);
            approx(m.m[i], m.mul(Mat4::IDENTITY).m[i], 1.0e-6);
        }
    }

    #[test]
    fn an_opposite_rotation_undoes_a_rotation() {
        let angle: f32 = 0.9;
        for rotate in [Mat4::rotation_x, Mat4::rotation_y, Mat4::rotation_z] {
            let round_trip = rotate(angle).mul(rotate(-angle));
            for i in 0..16 {
                approx(Mat4::IDENTITY.m[i], round_trip.m[i], 1.0e-6);
            }
        }

        let spun = Mat4::rotation_axis(0.3, 1.0, -0.7, 1.4)
            .mul(Mat4::rotation_axis(0.3, 1.0, -0.7, -1.4));
        for i in 0..16 {
            approx(Mat4::IDENTITY.m[i], spun.m[i], 1.0e-6);
        }
    }

    #[test]
    fn rotations_preserve_length() {
        let v = [0.3f32, -1.7, 2.2, 0.0];
        let before = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt();

        for rotate in [Mat4::rotation_x, Mat4::rotation_y, Mat4::rotation_z] {
            let r = rotate(1.1).transform(v);
            approx(before, (r[0] * r[0] + r[1] * r[1] + r[2] * r[2]).sqrt(), 1.0e-5);
        }

        let s = Mat4::rotation_axis(1.0, -2.0, 0.5, 1.1).transform(v);
        approx(before, (s[0] * s[0] + s[1] * s[1] + s[2] * s[2]).sqrt(), 1.0e-5);
    }

    #[test]
    fn translation_and_scale_sit_in_the_columns_opengl_expects() {
        let moved = Mat4::translation(2.0, -3.0, 5.0).transform([1.0, 1.0, 1.0, 1.0]);
        approx(3.0, moved[0], 1.0e-6);
        approx(-2.0, moved[1], 1.0e-6);
        approx(6.0, moved[2], 1.0e-6);
        approx(1.0, moved[3], 1.0e-6);

        let stretched = Mat4::scale(2.0, 3.0, 4.0).transform([1.0, 1.0, 1.0, 1.0]);
        approx(2.0, stretched[0], 1.0e-6);
        approx(3.0, stretched[1], 1.0e-6);
        approx(4.0, stretched[2], 1.0e-6);
        approx(1.0, stretched[3], 1.0e-6);
    }

    #[test]
    fn perspective_maps_the_near_and_far_planes_onto_the_depth_range() {
        let near: f32 = 0.05;
        let far: f32 = 1000.0;
        let p = Mat4::perspective(70.0 * std::f32::consts::PI / 180.0, 16.0 / 9.0, near, far);

        let at_near = p.transform([0.0, 0.0, -near, 1.0]);
        approx(near, at_near[3], 1.0e-6);
        approx(-1.0, at_near[2] / at_near[3], 1.0e-4);

        let at_far = p.transform([0.0, 0.0, -far, 1.0]);
        approx(far, at_far[3], 1.0e-6);
        approx(1.0, at_far[2] / at_far[3], 1.0e-4);
    }

    #[test]
    fn a_full_turn_about_an_axis_is_the_identity() {
        let full = Mat4::rotation_axis(0.3, 1.0, -0.7, 2.0 * std::f32::consts::PI);
        for i in 0..16 {
            approx(Mat4::IDENTITY.m[i], full.m[i], 1.0e-6);
        }
    }
}
