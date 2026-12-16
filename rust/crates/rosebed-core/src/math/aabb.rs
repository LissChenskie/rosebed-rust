//! Port of `src/math/Aabb.zig`.

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Aabb {
    pub min_x: f64,
    pub min_y: f64,
    pub min_z: f64,
    pub max_x: f64,
    pub max_y: f64,
    pub max_z: f64,
}

impl Aabb {
    pub const fn new(
        min_x: f64,
        min_y: f64,
        min_z: f64,
        max_x: f64,
        max_y: f64,
        max_z: f64,
    ) -> Aabb {
        Aabb {
            min_x,
            min_y,
            min_z,
            max_x,
            max_y,
            max_z,
        }
    }

    pub fn expand(self, x: f64, y: f64, z: f64) -> Aabb {
        Aabb {
            min_x: self.min_x - x,
            min_y: self.min_y - y,
            min_z: self.min_z - z,
            max_x: self.max_x + x,
            max_y: self.max_y + y,
            max_z: self.max_z + z,
        }
    }

    pub fn contract(self, x: f64, y: f64, z: f64) -> Aabb {
        self.expand(-x, -y, -z)
    }

    pub fn offset(self, x: f64, y: f64, z: f64) -> Aabb {
        Aabb {
            min_x: self.min_x + x,
            min_y: self.min_y + y,
            min_z: self.min_z + z,
            max_x: self.max_x + x,
            max_y: self.max_y + y,
            max_z: self.max_z + z,
        }
    }

    /// Grows the box only along the direction of travel.
    pub fn add_coord(self, x: f64, y: f64, z: f64) -> Aabb {
        let mut r = self;
        if x < 0.0 {
            r.min_x += x;
        }
        if x > 0.0 {
            r.max_x += x;
        }
        if y < 0.0 {
            r.min_y += y;
        }
        if y > 0.0 {
            r.max_y += y;
        }
        if z < 0.0 {
            r.min_z += z;
        }
        if z > 0.0 {
            r.max_z += z;
        }
        r
    }

    /// Touching boxes do not count as intersecting.
    pub fn intersects(self, other: Aabb) -> bool {
        if other.max_x <= self.min_x || other.min_x >= self.max_x {
            return false;
        }
        if other.max_y <= self.min_y || other.min_y >= self.max_y {
            return false;
        }
        if other.max_z <= self.min_z || other.min_z >= self.max_z {
            return false;
        }
        true
    }

    pub fn calculate_x_offset(self, other: Aabb, dx: f64) -> f64 {
        if other.max_y <= self.min_y || other.min_y >= self.max_y {
            return dx;
        }
        if other.max_z <= self.min_z || other.min_z >= self.max_z {
            return dx;
        }

        let mut d = dx;
        if d > 0.0 && other.max_x <= self.min_x {
            let clamp = self.min_x - other.max_x;
            if clamp < d {
                d = clamp;
            }
        }
        if d < 0.0 && other.min_x >= self.max_x {
            let clamp = self.max_x - other.min_x;
            if clamp > d {
                d = clamp;
            }
        }
        d
    }

    pub fn calculate_y_offset(self, other: Aabb, dy: f64) -> f64 {
        if other.max_x <= self.min_x || other.min_x >= self.max_x {
            return dy;
        }
        if other.max_z <= self.min_z || other.min_z >= self.max_z {
            return dy;
        }

        let mut d = dy;
        if d > 0.0 && other.max_y <= self.min_y {
            let clamp = self.min_y - other.max_y;
            if clamp < d {
                d = clamp;
            }
        }
        if d < 0.0 && other.min_y >= self.max_y {
            let clamp = self.max_y - other.min_y;
            if clamp > d {
                d = clamp;
            }
        }
        d
    }

    pub fn calculate_z_offset(self, other: Aabb, dz: f64) -> f64 {
        if other.max_x <= self.min_x || other.min_x >= self.max_x {
            return dz;
        }
        if other.max_y <= self.min_y || other.min_y >= self.max_y {
            return dz;
        }

        let mut d = dz;
        if d > 0.0 && other.max_z <= self.min_z {
            let clamp = self.min_z - other.max_z;
            if clamp < d {
                d = clamp;
            }
        }
        if d < 0.0 && other.min_z >= self.max_z {
            let clamp = self.max_z - other.min_z;
            if clamp > d {
                d = clamp;
            }
        }
        d
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn approx(expected: f64, actual: f64) {
        assert!((expected - actual).abs() < 1.0e-9, "expected {expected}, got {actual}");
    }

    #[test]
    fn intersects_detects_overlap_and_rejects_touching_boxes() {
        let a = Aabb::new(0.0, 0.0, 0.0, 1.0, 1.0, 1.0);
        let overlapping = Aabb::new(0.5, 0.5, 0.5, 1.5, 1.5, 1.5);
        let touching = Aabb::new(1.0, 0.0, 0.0, 2.0, 1.0, 1.0);
        assert!(a.intersects(overlapping));
        assert!(!a.intersects(touching));
    }

    #[test]
    fn calculate_x_offset_clamps_motion_at_the_point_of_contact() {
        let floor = Aabb::new(0.0, 0.0, 0.0, 1.0, 1.0, 1.0);
        let mover = Aabb::new(2.0, 0.0, 0.0, 3.0, 1.0, 1.0);
        approx(-1.0, floor.calculate_x_offset(mover, -5.0));
        approx(5.0, floor.calculate_x_offset(mover, 5.0));
    }

    #[test]
    fn expand_and_contract_are_inverses() {
        let a = Aabb::new(0.0, 0.0, 0.0, 1.0, 1.0, 1.0);
        let grown = a.expand(1.0, 1.0, 1.0);
        approx(-1.0, grown.min_x);
        approx(2.0, grown.max_x);
        let back = grown.contract(1.0, 1.0, 1.0);
        approx(a.min_x, back.min_x);
        approx(a.max_x, back.max_x);
    }

    #[test]
    fn calculate_y_and_z_offsets_clamp_motion_at_the_point_of_contact() {
        let block = Aabb::new(0.0, 0.0, 0.0, 1.0, 1.0, 1.0);

        let above = Aabb::new(0.0, 2.0, 0.0, 1.0, 3.0, 1.0);
        approx(-1.0, block.calculate_y_offset(above, -5.0));
        approx(5.0, block.calculate_y_offset(above, 5.0));

        let beyond = Aabb::new(0.0, 0.0, 2.0, 1.0, 1.0, 3.0);
        approx(-1.0, block.calculate_z_offset(beyond, -5.0));
        approx(5.0, block.calculate_z_offset(beyond, 5.0));
    }

    #[test]
    fn an_offset_is_untouched_when_the_boxes_miss_on_another_axis() {
        let block = Aabb::new(0.0, 0.0, 0.0, 1.0, 1.0, 1.0);
        let beside = Aabb::new(5.0, 2.0, 0.0, 6.0, 3.0, 1.0);

        approx(-5.0, block.calculate_x_offset(beside, -5.0));
        approx(-5.0, block.calculate_z_offset(beside, -5.0));
    }

    #[test]
    fn add_coord_grows_the_box_only_along_the_direction_of_travel() {
        let a = Aabb::new(0.0, 0.0, 0.0, 1.0, 1.0, 1.0);

        let forward = a.add_coord(2.0, 0.0, 0.0);
        approx(0.0, forward.min_x);
        approx(3.0, forward.max_x);

        let backward = a.add_coord(-2.0, 0.0, 0.0);
        approx(-2.0, backward.min_x);
        approx(1.0, backward.max_x);

        let still = a.add_coord(0.0, 0.0, 0.0);
        approx(a.min_y, still.min_y);
        approx(a.max_y, still.max_y);
    }

    #[test]
    fn offset_moves_a_box_without_resizing_it() {
        let a = Aabb::new(-1.0, 2.0, 0.5, 1.0, 4.0, 2.5);
        let moved = a.offset(3.0, -1.0, 0.25);

        approx(a.max_x - a.min_x, moved.max_x - moved.min_x);
        approx(a.max_y - a.min_y, moved.max_y - moved.min_y);
        approx(a.max_z - a.min_z, moved.max_z - moved.min_z);
        approx(2.0, moved.min_x);
        approx(1.0, moved.min_y);
        approx(0.75, moved.min_z);
    }

    #[test]
    fn intersects_is_symmetric_and_rejects_a_miss_on_any_single_axis() {
        let a = Aabb::new(0.0, 0.0, 0.0, 1.0, 1.0, 1.0);
        let overlapping = Aabb::new(0.5, 0.5, 0.5, 1.5, 1.5, 1.5);
        assert!(a.intersects(overlapping) && overlapping.intersects(a));

        let missing_y = Aabb::new(0.5, 5.0, 0.5, 1.5, 6.0, 1.5);
        assert!(!a.intersects(missing_y) && !missing_y.intersects(a));

        let missing_z = Aabb::new(0.5, 0.5, 5.0, 1.5, 1.5, 6.0);
        assert!(!a.intersects(missing_z) && !missing_z.intersects(a));
    }
}
