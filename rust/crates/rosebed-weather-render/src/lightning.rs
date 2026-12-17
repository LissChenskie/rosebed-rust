//! Port of `src/render/lightning.zig`.
//!
//! Builds a lightning bolt as a stack of tapered rings: a trunk of
//! `segments` cells plus `branches - 1` shorter forks, drawn `passes` times
//! with widening quads. The bolt is deterministic in its seed.

use rosebed_core::math::Vec3;
use rosebed_core::world::java_random::JavaRandom;

use rosebed_render_core::mesh_builder::MeshBuilder;

pub const SEGMENTS: usize = 8;
pub const SEGMENT_HEIGHT: f64 = 16.0;
pub const PASSES: usize = 4;
pub const BRANCHES: usize = 3;
pub const SHADE: f32 = 0.5;
pub const ALPHA: f32 = 0.3;
pub const TRUNK_JITTER: i32 = 11;
pub const BRANCH_JITTER: i32 = 31;
pub const PASS_WIDTH: f64 = 0.2;
pub const BASE_WIDTH: f64 = 0.1;
pub const RING_CORNERS: usize = 5;

fn bolt_color() -> [u8; 4] {
    [
        (0.9 * SHADE * 255.0) as u8,
        (0.9 * SHADE * 255.0) as u8,
        (1.0 * SHADE * 255.0) as u8,
        (ALPHA * 255.0) as u8,
    ]
}

fn corner_offset(corner: usize, width: f64) -> [f64; 2] {
    let mut dx = -width;
    let mut dz = -width;
    if corner == 1 || corner == 2 {
        dx += width * 2.0;
    }
    if corner == 2 || corner == 3 {
        dz += width * 2.0;
    }
    [dx, dz]
}

/// `append`. The allocator parameter is dropped: allocation failure aborts in
/// Rust, so the original `!void` is infallible.
pub fn append(mesh: &mut MeshBuilder, at: Vec3, seed: i64) {
    let mut drift = [0.0f64; SEGMENTS];
    let mut sway = [0.0f64; SEGMENTS];

    let mut walk = JavaRandom::new(seed);
    let mut x: f64 = 0.0;
    let mut z: f64 = 0.0;
    let mut index: usize = SEGMENTS;
    while index > 0 {
        index -= 1;
        drift[index] = x;
        sway[index] = z;
        x += f64::from(walk.next_int_bound(TRUNK_JITTER) - 5);
        z += f64::from(walk.next_int_bound(TRUNK_JITTER) - 5);
    }

    let tint = bolt_color();

    for pass in 0..PASSES {
        let mut rand = JavaRandom::new(seed);

        for branch in 0..BRANCHES {
            let top: usize = if branch > 0 {
                SEGMENTS - 1 - branch
            } else {
                SEGMENTS - 1
            };
            let bottom: usize = if branch > 0 { top.saturating_sub(2) } else { 0 };

            let mut offset_x = drift[top] - x;
            let mut offset_z = sway[top] - z;

            let mut level: usize = top + 1;
            while level > bottom {
                level -= 1;
                let prev_x = offset_x;
                let prev_z = offset_z;
                let jitter: i32 = if branch == 0 {
                    TRUNK_JITTER
                } else {
                    BRANCH_JITTER
                };
                let spread: f64 = if branch == 0 { 5.0 } else { 15.0 };
                offset_x += f64::from(rand.next_int_bound(jitter)) - spread;
                offset_z += f64::from(rand.next_int_bound(jitter)) - spread;

                let mut lower = BASE_WIDTH + pass as f64 * PASS_WIDTH;
                if branch == 0 {
                    lower *= level as f64 * 0.1 + 1.0;
                }

                let mut upper = BASE_WIDTH + pass as f64 * PASS_WIDTH;
                if branch == 0 {
                    upper *= (level as f64 - 1.0) * 0.1 + 1.0;
                }

                append_ring(
                    mesh,
                    at,
                    Ring {
                        level,
                        lower,
                        upper,
                        offset_x,
                        offset_z,
                        prev_x,
                        prev_z,
                    },
                    tint,
                );
            }
        }
    }
}

struct Ring {
    level: usize,
    lower: f64,
    upper: f64,
    offset_x: f64,
    offset_z: f64,
    prev_x: f64,
    prev_z: f64,
}

fn append_ring(mesh: &mut MeshBuilder, at: Vec3, ring: Ring, tint: [u8; 4]) {
    let bottom = at.y + ring.level as f64 * SEGMENT_HEIGHT;
    let top = at.y + (ring.level + 1) as f64 * SEGMENT_HEIGHT;

    for corner in 0..RING_CORNERS - 1 {
        let near = corner_offset(corner, ring.lower);
        let far = corner_offset(corner + 1, ring.lower);
        let near_top = corner_offset(corner, ring.upper);
        let far_top = corner_offset(corner + 1, ring.upper);

        mesh.quad(
            [
                point(mesh, at, near[0] + ring.offset_x, bottom, near[1] + ring.offset_z),
                point(mesh, at, far[0] + ring.offset_x, bottom, far[1] + ring.offset_z),
                point(mesh, at, far_top[0] + ring.prev_x, top, far_top[1] + ring.prev_z),
                point(mesh, at, near_top[0] + ring.prev_x, top, near_top[1] + ring.prev_z),
            ],
            [[0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 1.0]],
            tint,
        );
    }
}

fn point(mesh: &MeshBuilder, at: Vec3, dx: f64, y: f64, dz: f64) -> [f32; 3] {
    mesh.local(at.x + 0.5 + dx, y, at.z + 0.5 + dz)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_same_seed_draws_the_same_bolt_twice() {
        let mut first = MeshBuilder::default();
        let mut second = MeshBuilder::default();

        append(&mut first, Vec3::new(0.0, 0.0, 0.0), -99);
        append(&mut second, Vec3::new(0.0, 0.0, 0.0), -99);

        assert_eq!(first.vertices.len(), second.vertices.len());
        for (a, b) in first.vertices.iter().zip(&second.vertices) {
            assert_eq!(a.x, b.x);
            assert_eq!(a.y, b.y);
            assert_eq!(a.z, b.z);
        }
    }

    #[test]
    fn a_bolt_climbs_from_the_ground_toward_the_cloud_deck() {
        let mut mesh = MeshBuilder::default();

        append(&mut mesh, Vec3::new(0.0, 60.0, 0.0), 7);

        let mut lowest: f32 = f32::MAX;
        let mut highest: f32 = -f32::MAX;
        for vertex in &mesh.vertices {
            lowest = lowest.min(vertex.y);
            highest = highest.max(vertex.y);
        }
        assert!((60.0f32 - lowest).abs() <= 1.0e-3);
        assert!(highest > 60.0 + SEGMENT_HEIGHT as f32);
    }
}
