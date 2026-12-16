//! Port of `src/math/Frustum.zig`.

use crate::math::mat4::Mat4;

pub type Plane = [f32; 4];

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Frustum {
    pub planes: [Plane; 6],
}

fn normalized(plane: Plane) -> Plane {
    let length = (plane[0] * plane[0] + plane[1] * plane[1] + plane[2] * plane[2]).sqrt();
    if length == 0.0 {
        return plane;
    }
    [
        plane[0] / length,
        plane[1] / length,
        plane[2] / length,
        plane[3] / length,
    ]
}

fn row(matrix: [f32; 16], index: usize) -> Plane {
    [
        matrix[index],
        matrix[4 + index],
        matrix[8 + index],
        matrix[12 + index],
    ]
}

impl Frustum {
    pub fn from_view_projection(view_projection: Mat4) -> Frustum {
        let m = view_projection.m;

        let w = row(m, 3);
        let mut planes = [[0.0f32; 4]; 6];
        for axis in 0..3 {
            let a = row(m, axis);
            for i in 0..4 {
                planes[axis * 2][i] = w[i] + a[i];
                planes[axis * 2 + 1][i] = w[i] - a[i];
            }
        }
        for plane in &mut planes {
            *plane = normalized(*plane);
        }
        Frustum { planes }
    }

    pub fn contains_box(&self, min: [f32; 3], max: [f32; 3]) -> bool {
        for plane in self.planes {
            let nearest = [
                if plane[0] >= 0.0 { max[0] } else { min[0] },
                if plane[1] >= 0.0 { max[1] } else { min[1] },
                if plane[2] >= 0.0 { max[2] } else { min[2] },
            ];
            if plane[0] * nearest[0] + plane[1] * nearest[1] + plane[2] * nearest[2] + plane[3] < 0.0
            {
                return false;
            }
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn looking_down_negative_z() -> Mat4 {
        Mat4::perspective(70.0 * std::f32::consts::PI / 180.0, 16.0 / 9.0, 0.05, 1000.0)
    }

    #[test]
    fn a_box_straight_ahead_is_inside_and_one_behind_the_camera_is_not() {
        let frustum = Frustum::from_view_projection(looking_down_negative_z());

        assert!(frustum.contains_box([-1.0, -1.0, -20.0], [1.0, 1.0, -18.0]));
        assert!(!frustum.contains_box([-1.0, -1.0, 18.0], [1.0, 1.0, 20.0]));
    }

    #[test]
    fn a_box_far_off_to_the_side_falls_outside_the_cone() {
        let frustum = Frustum::from_view_projection(looking_down_negative_z());

        assert!(!frustum.contains_box([500.0, -1.0, -20.0], [520.0, 1.0, -18.0]));
        assert!(!frustum.contains_box([-1.0, 500.0, -20.0], [1.0, 520.0, -18.0]));
    }

    #[test]
    fn a_box_beyond_the_far_plane_is_culled() {
        let frustum = Frustum::from_view_projection(looking_down_negative_z());

        assert!(frustum.contains_box([-1.0, -1.0, -900.0], [1.0, 1.0, -800.0]));
        assert!(!frustum.contains_box([-1.0, -1.0, -2000.0], [1.0, 1.0, -1500.0]));
    }

    #[test]
    fn a_box_the_camera_sits_inside_is_never_culled() {
        let frustum = Frustum::from_view_projection(looking_down_negative_z());
        assert!(frustum.contains_box([-50.0, -50.0, -50.0], [50.0, 50.0, 50.0]));
    }

    #[test]
    fn turning_the_camera_around_swaps_which_side_is_visible() {
        let projection = looking_down_negative_z();
        let behind =
            Frustum::from_view_projection(projection.mul(Mat4::rotation_y(std::f32::consts::PI)));

        assert!(behind.contains_box([-1.0, -1.0, 18.0], [1.0, 1.0, 20.0]));
        assert!(!behind.contains_box([-1.0, -1.0, -20.0], [1.0, 1.0, -18.0]));
    }

    #[test]
    fn a_box_just_clipping_the_edge_of_the_view_still_counts_as_visible() {
        let frustum = Frustum::from_view_projection(looking_down_negative_z());
        assert!(frustum.contains_box([-1000.0, -1.0, -20.0], [0.0, 1.0, -18.0]));
    }
}
