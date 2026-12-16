//! Port of `src/world/BlockPos.zig`.

use crate::math::Vec3;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct BlockPos {
    pub x: i32,
    pub y: i32,
    pub z: i32,
}

impl BlockPos {
    pub const fn new(x: i32, y: i32, z: i32) -> BlockPos {
        BlockPos { x, y, z }
    }

    pub fn offset(self, dx: i32, dy: i32, dz: i32) -> BlockPos {
        BlockPos {
            x: self.x.wrapping_add(dx),
            y: self.y.wrapping_add(dy),
            z: self.z.wrapping_add(dz),
        }
    }

    pub fn to_vec3(self) -> Vec3 {
        Vec3::new(self.x as f64, self.y as f64, self.z as f64)
    }

    pub fn center(self) -> Vec3 {
        let corner = self.to_vec3();
        Vec3::new(corner.x + 0.5, corner.y + 0.5, corner.z + 0.5)
    }

    pub fn distance_to(self, other: BlockPos) -> f32 {
        let dx = other.x.wrapping_sub(self.x) as f32;
        let dy = other.y.wrapping_sub(self.y) as f32;
        let dz = other.z.wrapping_sub(self.z) as f32;
        (dx * dx + dy * dy + dz * dz).sqrt()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn offset_shifts_each_axis() {
        let p = BlockPos::new(1, 2, 3).offset(-1, 10, 0);
        assert_eq!(p, BlockPos::new(0, 12, 3));
    }

    #[test]
    fn to_vec3_and_center_differ_by_half_a_block() {
        let p = BlockPos::new(-3, 7, 0);
        let corner = p.to_vec3();
        let center = p.center();
        assert_eq!(corner, Vec3::new(-3.0, 7.0, 0.0));
        assert_eq!(center, Vec3::new(-2.5, 7.5, 0.5));
    }

    #[test]
    fn distance_to_matches_a_3_4_5_triangle() {
        let a = BlockPos::new(0, 0, 0);
        let b = BlockPos::new(3, 4, 0);
        assert!((a.distance_to(b) - 5.0).abs() < 1.0e-6);
        assert_eq!(a.distance_to(b), b.distance_to(a));
    }
}
