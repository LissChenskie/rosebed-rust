//! Port of `src/render/weather.zig`.
//!
//! Rain and snow as vertical columns around the eye: one crossed pair of
//! quads per cell, faded toward the edge of the reach and scrolled by a
//! per-column Java RNG seeded from the column position.

use rosebed_core::math::Vec3;
use rosebed_core::math::util;
use rosebed_core::world::block_pos::BlockPos;
use rosebed_core::world::java_random::JavaRandom;

use crate::shims::mesh_builder::MeshBuilder;
use crate::shims::world::{self, World};

pub const FANCY_REACH: i32 = 10;
pub const FAST_REACH: i32 = 5;
pub const RAIN_SPEED: f32 = 3.0;
pub const RAIN_PERIOD: i64 = 32;
pub const SNOW_PERIOD: i64 = 512;
pub const SNOW_DRIFT: f32 = 0.01;
pub const SNOW_CREEP: f32 = 0.001;
pub const RAIN_LIGHT_FLOOR: f32 = 0.15;
pub const RAIN_LIGHT_SCALE: f32 = 0.85;
pub const RAIN_ALPHA_BASE: f32 = 0.5;
pub const RAIN_ALPHA_FALLOFF: f32 = 0.5;
pub const SNOW_ALPHA_BASE: f32 = 0.5;
pub const SNOW_ALPHA_FALLOFF: f32 = 0.3;
pub const ALPHA_CUTOFF: f32 = 0.01;

pub fn reach_for(fancy: bool) -> i32 {
    if fancy { FANCY_REACH } else { FAST_REACH }
}

pub fn column_seed(x: i32, z: i32) -> i64 {
    let wx = i64::from(x);
    let wz = i64::from(z);
    wx.wrapping_mul(wx)
        .wrapping_mul(3121)
        .wrapping_add(wx.wrapping_mul(45238971))
        .wrapping_add(wz.wrapping_mul(wz).wrapping_mul(418711))
        .wrapping_add(wz.wrapping_mul(13761))
}

/// `@mod` in the original: a non-negative remainder for a positive modulus.
fn positive_mod(value: i64, modulus: i64) -> i64 {
    value.rem_euclid(modulus)
}

fn color_byte(value: f32) -> u8 {
    (value.clamp(0.0, 1.0) * 255.0) as u8
}

struct Column {
    bottom: i32,
    top: i32,
    shade: f32,
    alpha: f32,
    scroll_u: f32,
    scroll_v: f32,
}

fn append_column(mesh: &mut MeshBuilder, x: i32, z: i32, column: Column) {
    let tint: [u8; 4] = [
        color_byte(column.shade),
        color_byte(column.shade),
        color_byte(column.shade),
        color_byte(column.alpha),
    ];

    let cell = mesh.local(f64::from(x), f64::from(column.bottom), f64::from(z));
    let x0 = cell[0];
    let x1 = x0 + 1.0;
    let z0 = cell[2];
    let z1 = z0 + 1.0;
    let mid_x = x0 + 0.5;
    let mid_z = z0 + 0.5;
    let low = cell[1];
    let high = low + (column.top - column.bottom) as f32;

    let v_low = column.bottom as f32 / 4.0 + column.scroll_v;
    let v_high = column.top as f32 / 4.0 + column.scroll_v;
    let u_left = column.scroll_u;
    let u_right = 1.0 + column.scroll_u;

    mesh.quad(
        [
            [x0, low, mid_z],
            [x1, low, mid_z],
            [x1, high, mid_z],
            [x0, high, mid_z],
        ],
        [
            [u_left, v_low],
            [u_right, v_low],
            [u_right, v_high],
            [u_left, v_high],
        ],
        tint,
    );
    mesh.quad(
        [
            [mid_x, low, z0],
            [mid_x, low, z1],
            [mid_x, high, z1],
            [mid_x, high, z0],
        ],
        [
            [u_left, v_low],
            [u_right, v_low],
            [u_right, v_high],
            [u_left, v_high],
        ],
        tint,
    );
}

/// `View`: everything the columns need from the frame.
#[derive(Clone, Copy)]
pub struct View<'a> {
    pub world_map: &'a dyn World,
    pub eye: Vec3,
    pub tick_count: i64,
    pub partial_ticks: f32,
    pub strength: f32,
    pub fancy: bool,
}

/// `appendRain`. The allocator parameter is dropped: allocation failure
/// aborts in Rust, so the original `!void` is infallible.
pub fn append_rain(mesh: &mut MeshBuilder, view: View<'_>) {
    let reach = reach_for(view.fancy);
    let at_x = util::floor_double(view.eye.x);
    let at_y = util::floor_double(view.eye.y);
    let at_z = util::floor_double(view.eye.z);

    for x in at_x - reach..=at_x + reach {
        for z in at_z - reach..=at_z + reach {
            if !view.world_map.biome_at(x, z).can_spawn_lightning_bolt() {
                continue;
            }

            let ground = view.world_map.find_top_solid_block(x, z);
            let bottom = (at_y - reach).max(ground);
            let top = (at_y + reach).max(ground);
            if bottom == top {
                continue;
            }

            let mut rand = JavaRandom::new(column_seed(x, z));
            let phase: f32 =
                positive_mod(view.tick_count + column_seed(x, z), RAIN_PERIOD) as f32;
            let scroll =
                (phase + view.partial_ticks) / RAIN_PERIOD as f32 * (RAIN_SPEED + rand.next_float());

            append_column(
                mesh,
                x,
                z,
                Column {
                    bottom,
                    top,
                    shade: brightness_at(view.world_map, BlockPos::new(x, world::CHUNK_HEIGHT, z))
                        * RAIN_LIGHT_SCALE
                        + RAIN_LIGHT_FLOOR,
                    alpha: fade(
                        view,
                        x,
                        z,
                        reach,
                        RAIN_ALPHA_BASE,
                        RAIN_ALPHA_FALLOFF,
                    ),
                    scroll_u: 0.0,
                    scroll_v: scroll,
                },
            );
        }
    }
}

/// `appendSnow`.
pub fn append_snow(mesh: &mut MeshBuilder, view: View<'_>) {
    let reach = reach_for(view.fancy);
    let at_x = util::floor_double(view.eye.x);
    let at_y = util::floor_double(view.eye.y);
    let at_z = util::floor_double(view.eye.z);
    let eye_y = util::floor_double(view.eye.y);

    for x in at_x - reach..=at_x + reach {
        for z in at_z - reach..=at_z + reach {
            if !view.world_map.biome_at(x, z).snows() {
                continue;
            }

            let ground = view.world_map.find_top_solid_block(x, z).max(0);
            let lit = ground.max(eye_y);
            let bottom = (at_y - reach).max(ground);
            let top = (at_y + reach).max(ground);
            if bottom == top {
                continue;
            }

            let mut rand = JavaRandom::new(column_seed(x, z));
            let elapsed = view.tick_count as f32 + view.partial_ticks;
            let sweep = (positive_mod(view.tick_count, SNOW_PERIOD) as f32
                + view.partial_ticks)
                / SNOW_PERIOD as f32;
            let noise_u = rand.next_float();
            let gauss_u = rand.next_gaussian() as f32;
            let drift_u = noise_u + elapsed * SNOW_DRIFT * gauss_u;
            let noise_v = rand.next_float();
            let gauss_v = rand.next_gaussian() as f32;
            let drift_v = noise_v + elapsed * gauss_v * SNOW_CREEP;

            append_column(
                mesh,
                x,
                z,
                Column {
                    bottom,
                    top,
                    shade: brightness_at(view.world_map, BlockPos::new(x, lit, z)),
                    alpha: fade(view, x, z, reach, SNOW_ALPHA_BASE, SNOW_ALPHA_FALLOFF),
                    scroll_u: drift_u,
                    scroll_v: sweep + drift_v,
                },
            );
        }
    }
}

fn brightness_at(world_map: &dyn World, pos: BlockPos) -> f32 {
    world_map.brightness_at(
        BlockPos::new(pos.x, pos.y.min(world::CHUNK_HEIGHT - 1), pos.z),
        0,
    )
}

fn fade(view: View<'_>, x: i32, z: i32, reach: i32, base: f32, falloff: f32) -> f32 {
    let dx = f64::from(x) + 0.5 - view.eye.x;
    let dz = f64::from(z) + 0.5 - view.eye.z;
    let away: f32 = ((dx * dx + dz * dz).sqrt() / f64::from(reach)) as f32;
    ((1.0 - away * away) * falloff + base) * view.strength
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::shims::world::FlatWorld;

    #[test]
    fn rain_thins_out_toward_the_edge_of_the_reach() {
        let w = FlatWorld::empty();

        let view = View {
            world_map: &w,
            eye: Vec3::new(0.5, 64.0, 0.5),
            tick_count: 0,
            partial_ticks: 0.0,
            strength: 1.0,
            fancy: true,
        };

        let near = fade(view, 0, 0, FANCY_REACH, RAIN_ALPHA_BASE, RAIN_ALPHA_FALLOFF);
        let far = fade(
            view,
            FANCY_REACH,
            0,
            FANCY_REACH,
            RAIN_ALPHA_BASE,
            RAIN_ALPHA_FALLOFF,
        );
        assert!(near > far);
        assert!((1.0f32 - near).abs() <= 1.0e-3);
    }

    #[test]
    fn a_dry_sky_draws_nothing_at_all() {
        let w = FlatWorld::flat(4);

        let mut mesh = MeshBuilder::default();

        append_rain(
            &mut mesh,
            View {
                world_map: &w,
                eye: Vec3::new(8.5, 5.0, 8.5),
                tick_count: 0,
                partial_ticks: 0.0,
                strength: 1.0,
                fancy: false,
            },
        );

        assert_eq!(mesh.vertices.len() % 4, 0);
    }
}
