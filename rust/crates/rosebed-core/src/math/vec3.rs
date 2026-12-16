//! Port of `src/math/Vec3.zig`.

use crate::math::util;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Vec3 {
    pub x: f64,
    pub y: f64,
    pub z: f64,
}

/// `(f32) 1.0e-7` widened to f64, as in the original.
const INTERMEDIATE_EPSILON: f64 = 1.0e-7f32 as f64;

impl Vec3 {
    pub const ZERO: Vec3 = Vec3 {
        x: 0.0,
        y: 0.0,
        z: 0.0,
    };

    pub const fn new(x: f64, y: f64, z: f64) -> Vec3 {
        Vec3 { x, y, z }
    }

    pub fn add(self, other: Vec3) -> Vec3 {
        Vec3::new(self.x + other.x, self.y + other.y, self.z + other.z)
    }

    pub fn sub(self, other: Vec3) -> Vec3 {
        Vec3::new(self.x - other.x, self.y - other.y, self.z - other.z)
    }

    pub fn scale(self, s: f64) -> Vec3 {
        Vec3::new(self.x * s, self.y * s, self.z * s)
    }

    pub fn lerp(self, other: Vec3, t: f64) -> Vec3 {
        // `a + (b - a) * t`, not `a * (1 - t) + b * t`.
        self.add(other.sub(self).scale(t))
    }

    /// Summed left to right, matching the reference's lane order.
    pub fn dot(self, other: Vec3) -> f64 {
        self.x * other.x + self.y * other.y + self.z * other.z
    }

    pub fn cross(self, other: Vec3) -> Vec3 {
        Vec3::new(
            self.y * other.z - self.z * other.y,
            self.z * other.x - self.x * other.z,
            self.x * other.y - self.y * other.x,
        )
    }

    /// Summed left to right, matching the reference's lane order.
    pub fn length_squared(self) -> f64 {
        self.x * self.x + self.y * self.y + self.z * self.z
    }

    pub fn length(self) -> f64 {
        util::sqrt_f(self.length_squared()) as f64
    }

    pub fn distance_squared_to(self, other: Vec3) -> f64 {
        other.sub(self).length_squared()
    }

    pub fn distance_to(self, other: Vec3) -> f64 {
        util::sqrt_f(self.distance_squared_to(other)) as f64
    }

    pub fn normalize(self) -> Vec3 {
        let len = self.length();
        if len < 1.0e-4 {
            return Vec3::ZERO;
        }
        // Divides by the length instead of scaling by its reciprocal.
        Vec3::new(self.x / len, self.y / len, self.z / len)
    }

    pub fn rotate_x(self, angle: f32) -> Vec3 {
        let c = util::cos(angle) as f64;
        let s = util::sin(angle) as f64;
        Vec3::new(self.x, self.y * c + self.z * s, self.z * c - self.y * s)
    }

    pub fn rotate_y(self, angle: f32) -> Vec3 {
        let c = util::cos(angle) as f64;
        let s = util::sin(angle) as f64;
        Vec3::new(self.x * c + self.z * s, self.y, self.z * c - self.x * s)
    }

    fn intermediate(self, other: Vec3, a_axis: f64, b_axis: f64, plane: f64) -> Option<Vec3> {
        let along = b_axis - a_axis;
        if along * along < INTERMEDIATE_EPSILON {
            return None;
        }
        let t = (plane - a_axis) / along;
        if !(0.0..=1.0).contains(&t) {
            return None;
        }
        Some(self.add(other.sub(self).scale(t)))
    }

    pub fn intermediate_with_x(self, other: Vec3, plane_x: f64) -> Option<Vec3> {
        self.intermediate(other, self.x, other.x, plane_x)
    }

    pub fn intermediate_with_y(self, other: Vec3, plane_y: f64) -> Option<Vec3> {
        self.intermediate(other, self.y, other.y, plane_y)
    }

    pub fn intermediate_with_z(self, other: Vec3, plane_z: f64) -> Option<Vec3> {
        self.intermediate(other, self.z, other.z, plane_z)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn approx(expected: f64, actual: f64, eps: f64) {
        assert!(
            (expected - actual).abs() < eps,
            "expected {expected}, got {actual}"
        );
    }

    #[test]
    fn length_and_distance_to_match_a_3_4_5_triangle() {
        let v = Vec3::new(3.0, 4.0, 0.0);
        approx(5.0, v.length(), 1.0e-6);
        approx(5.0, Vec3::new(0.0, 0.0, 0.0).distance_to(v), 1.0e-6);
    }

    #[test]
    fn normalize_produces_a_unit_vector() {
        let v = Vec3::new(3.0, 4.0, 0.0).normalize();
        approx(1.0, v.length(), 1.0e-6);
    }

    #[test]
    fn cross_product_of_orthogonal_unit_axes() {
        let x = Vec3::new(1.0, 0.0, 0.0);
        let y = Vec3::new(0.0, 1.0, 0.0);
        let z = x.cross(y);
        approx(0.0, z.x, 1.0e-9);
        approx(0.0, z.y, 1.0e-9);
        approx(1.0, z.z, 1.0e-9);
    }

    #[test]
    fn intermediate_with_y_finds_the_segment_plane_crossing() {
        let a = Vec3::new(0.0, 0.0, 0.0);
        let b = Vec3::new(0.0, 10.0, 0.0);
        let hit = a.intermediate_with_y(b, 5.0).unwrap();
        approx(5.0, hit.y, 1.0e-9);
        assert!(a.intermediate_with_y(b, 20.0).is_none());
    }

    #[test]
    fn normalize_divides_by_the_length_rather_than_scaling_by_its_reciprocal() {
        let v = Vec3::new(0.37, 1.5, -2.25);
        let len = v.length();
        let n = v.normalize();
        assert_eq!(v.x / len, n.x);
        assert_eq!(v.y / len, n.y);
        assert_eq!(v.z / len, n.z);
    }

    #[test]
    fn normalize_collapses_a_vector_shorter_than_the_reference_cutoff() {
        let tiny = Vec3::new(1.0e-5, 0.0, 0.0).normalize();
        assert_eq!(tiny.x, 0.0);
        assert_eq!(tiny.y, 0.0);
        assert_eq!(tiny.z, 0.0);

        let kept = Vec3::new(1.0e-3, 0.0, 0.0).normalize();
        approx(1.0, kept.x, 1.0e-6);
    }

    #[test]
    fn dot_and_cross_agree_with_worked_examples() {
        approx(24.0, Vec3::new(-1.0, 2.0, 3.0).dot(Vec3::new(4.0, 5.0, 6.0)), 1.0e-9);

        let c = Vec3::new(-3.0, 0.0, -2.0).cross(Vec3::new(5.0, -1.0, 2.0));
        approx(-2.0, c.x, 1.0e-9);
        approx(-4.0, c.y, 1.0e-9);
        approx(3.0, c.z, 1.0e-9);
    }

    #[test]
    fn cross_is_anticommutative_and_orthogonal_to_both_inputs() {
        let a = Vec3::new(1.5, -2.0, 0.75);
        let b = Vec3::new(-0.25, 3.0, 4.0);
        let c = a.cross(b);

        approx(0.0, c.dot(a), 1.0e-12);
        approx(0.0, c.dot(b), 1.0e-12);

        let flipped = b.cross(a);
        approx(-c.x, flipped.x, 1.0e-12);
        approx(-c.y, flipped.y, 1.0e-12);
        approx(-c.z, flipped.z, 1.0e-12);
    }

    #[test]
    fn lerp_hits_both_endpoints_and_the_midpoint() {
        let a = Vec3::new(-1.0, 2.0, 7.0);
        let b = Vec3::new(3.0, -6.0, 1.0);

        let start = a.lerp(b, 0.0);
        approx(a.x, start.x, 1.0e-12);
        approx(a.z, start.z, 1.0e-12);

        let end = a.lerp(b, 1.0);
        approx(b.x, end.x, 1.0e-12);
        approx(b.z, end.z, 1.0e-12);

        let middle = a.lerp(b, 0.5);
        approx(1.0, middle.x, 1.0e-12);
        approx(-2.0, middle.y, 1.0e-12);
        approx(4.0, middle.z, 1.0e-12);
    }

    #[test]
    fn rotate_x_and_rotate_y_turn_the_axes_the_way_the_reference_does() {
        let quarter: f32 = std::f32::consts::FRAC_PI_2;

        let x_turned = Vec3::new(0.0, 0.0, 1.0).rotate_x(quarter);
        approx(1.0, x_turned.y, 1.0e-4);
        approx(0.0, x_turned.z, 1.0e-4);

        let y_turned = Vec3::new(1.0, 0.0, 0.0).rotate_y(quarter);
        approx(0.0, y_turned.x, 1.0e-4);
        approx(-1.0, y_turned.z, 1.0e-4);
    }

    #[test]
    fn a_rotation_preserves_length() {
        let v = Vec3::new(0.3, -1.7, 2.2);
        approx(v.length(), v.rotate_x(1.1).length(), 1.0e-4);
        approx(v.length(), v.rotate_y(1.1).length(), 1.0e-4);
    }

    #[test]
    fn intermediate_with_ignores_a_segment_that_barely_crosses_the_plane() {
        let a = Vec3::new(0.0, 0.0, 0.0);
        assert!(a.intermediate_with_x(Vec3::new(3.16e-4, 0.0, 0.0), 1.58e-4).is_none());
        assert!(a.intermediate_with_x(Vec3::new(3.17e-4, 0.0, 0.0), 1.585e-4).is_some());
    }

    #[test]
    fn each_intermediate_axis_reads_its_own_component() {
        let a = Vec3::new(0.0, 0.0, 0.0);
        let b = Vec3::new(10.0, 20.0, 40.0);

        let on_x = a.intermediate_with_x(b, 5.0).unwrap();
        approx(5.0, on_x.x, 1.0e-9);
        approx(10.0, on_x.y, 1.0e-9);
        approx(20.0, on_x.z, 1.0e-9);

        let on_z = a.intermediate_with_z(b, 10.0).unwrap();
        approx(2.5, on_z.x, 1.0e-9);
        approx(5.0, on_z.y, 1.0e-9);
        approx(10.0, on_z.z, 1.0e-9);

        assert!(a.intermediate_with_x(b, 20.0).is_none());
        assert!(a.intermediate_with_z(b, -1.0).is_none());
    }

    #[test]
    fn distance_to_and_length_squared_agree_with_each_other() {
        let a = Vec3::new(1.5, -2.0, 0.75);
        let b = Vec3::new(-0.25, 3.0, 4.0);

        approx(b.sub(a).length(), a.distance_to(b), 1.0e-6);
        approx(a.distance_squared_to(b), b.distance_squared_to(a), 1.0e-9);
        approx(b.sub(a).length_squared(), a.distance_squared_to(b), 1.0e-9);
    }

    #[test]
    fn dot_and_length_squared_sum_left_to_right_like_the_reference() {
        let mut i: u32 = 1;
        while i < 2000 {
            let f = i as f64;
            let v = Vec3::new(f * 0.017, f * -2.3033, f * 0.9111);
            let w = Vec3::new(f * 0.7, f * 1.13, f * -0.31);

            assert_eq!((v.x * v.x + v.y * v.y) + v.z * v.z, v.length_squared());
            assert_eq!((v.x * w.x + v.y * w.y) + v.z * w.z, v.dot(w));
            assert_eq!(
                ((w.x - v.x) * (w.x - v.x) + (w.y - v.y) * (w.y - v.y)) + (w.z - v.z) * (w.z - v.z),
                v.distance_squared_to(w)
            );
            i += 1;
        }
    }
}
