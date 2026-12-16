//! PORT-STUB: the `caves.zig` carver, extracted from
//! `src/world/gen/caves.zig`.
//!
//! Ported in full (both variants) because `NetherGenerator.generateShape`
//! carves caves and the block-for-block reference test depends on the exact
//! sequence of random draws.

use rosebed_core::math::util;
use rosebed_core::world::java_random::JavaRandom;

use crate::shim::block::Block;
use crate::shim::chunk::Chunk;

const CHUNK_RADIUS: i32 = 8;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Variant {
    Overworld,
    Nether,
}

#[allow(clippy::too_many_arguments)]
fn carve_tunnel(
    variant: Variant,
    target_chunk_x: i32,
    target_chunk_z: i32,
    chunk: &mut Chunk,
    rand: &mut JavaRandom,
    x_in: f64,
    y_in: f64,
    z_in: f64,
    radius: f32,
    yaw_in: f32,
    pitch_in: f32,
    start_step_in: i32,
    total_steps_in: i32,
    vertical_stretch: f64,
) {
    let center_x: f64 = (target_chunk_x * 16 + 8) as f64;
    let center_z: f64 = (target_chunk_z * 16 + 8) as f64;
    let mut x = x_in;
    let mut y = y_in;
    let mut z = z_in;
    let mut yaw = yaw_in;
    let mut pitch = pitch_in;
    let mut yaw_velocity: f32 = 0.0;
    let mut pitch_velocity: f32 = 0.0;

    let mut branch_rand = JavaRandom::new(rand.next_long());

    let mut total_steps = total_steps_in;
    if total_steps <= 0 {
        let max_len = CHUNK_RADIUS * 16 - 16;
        total_steps = max_len - branch_rand.next_int_bound(max_len / 4);
    }

    let mut start_step = start_step_in;
    let mut is_room = false;
    if start_step == -1 {
        start_step = total_steps / 2;
        is_room = true;
    }

    let branch_step = branch_rand.next_int_bound(total_steps / 2) + total_steps / 4;
    let thick = branch_rand.next_int_bound(6) == 0;

    let mut step = start_step;
    while step < total_steps {
        let step_f = step as f32;
        let total_f = total_steps as f32;
        let horizontal_radius: f64 =
            1.5 + (util::sin(step_f * std::f32::consts::PI / total_f) * radius) as f64;
        let vertical_radius = horizontal_radius * vertical_stretch;

        let cos_pitch = util::cos(pitch);
        let sin_pitch = util::sin(pitch);
        x += (util::cos(yaw) * cos_pitch) as f64;
        y += sin_pitch as f64;
        z += (util::sin(yaw) * cos_pitch) as f64;

        pitch *= if thick { 0.92 } else { 0.7 };
        pitch += pitch_velocity * 0.1;
        yaw += yaw_velocity * 0.1;
        pitch_velocity *= 0.9;
        yaw_velocity *= 12.0 / 16.0;
        pitch_velocity +=
            (branch_rand.next_float() - branch_rand.next_float()) * branch_rand.next_float() * 2.0;
        yaw_velocity +=
            (branch_rand.next_float() - branch_rand.next_float()) * branch_rand.next_float() * 4.0;

        if !is_room && step == branch_step && radius > 1.0 {
            carve_tunnel(
                variant,
                target_chunk_x,
                target_chunk_z,
                chunk,
                rand,
                x,
                y,
                z,
                branch_rand.next_float() * 0.5 + 0.5,
                yaw - std::f32::consts::PI * 0.5,
                pitch / 3.0,
                step,
                total_steps,
                1.0,
            );
            carve_tunnel(
                variant,
                target_chunk_x,
                target_chunk_z,
                chunk,
                rand,
                x,
                y,
                z,
                branch_rand.next_float() * 0.5 + 0.5,
                yaw + std::f32::consts::PI * 0.5,
                pitch / 3.0,
                step,
                total_steps,
                1.0,
            );
            return;
        }

        if !is_room && branch_rand.next_int_bound(4) == 0 {
            step += 1;
            continue;
        }

        let dx = x - center_x;
        let dz = z - center_z;
        let remaining: f64 = (total_steps - step) as f64;
        let max_dist: f64 = (radius + 2.0 + 16.0) as f64;
        if dx * dx + dz * dz - remaining * remaining > max_dist * max_dist {
            return;
        }

        if x < center_x - 16.0 - horizontal_radius * 2.0
            || z < center_z - 16.0 - horizontal_radius * 2.0
            || x > center_x + 16.0 + horizontal_radius * 2.0
            || z > center_z + 16.0 + horizontal_radius * 2.0
        {
            step += 1;
            continue;
        }

        let mut x0 = util::floor_double(x - horizontal_radius) - target_chunk_x * 16 - 1;
        let mut x1 = util::floor_double(x + horizontal_radius) - target_chunk_x * 16 + 1;
        let mut y0 = util::floor_double(y - vertical_radius) - 1;
        let mut y1 = util::floor_double(y + vertical_radius) + 1;
        let mut z0 = util::floor_double(z - horizontal_radius) - target_chunk_z * 16 - 1;
        let mut z1 = util::floor_double(z + horizontal_radius) - target_chunk_z * 16 + 1;

        if x0 < 0 {
            x0 = 0;
        }
        if x1 > 16 {
            x1 = 16;
        }
        if y0 < 1 {
            y0 = 1;
        }
        if y1 > 120 {
            y1 = 120;
        }
        if z0 < 0 {
            z0 = 0;
        }
        if z1 > 16 {
            z1 = 16;
        }

        let mut found_fluid = false;
        let mut bx = x0;
        'fluid_scan: while bx < x1 {
            let mut bz = z0;
            while bz < z1 {
                let on_shell = bx == x0 || bx == x1 - 1 || bz == z0 || bz == z1 - 1;
                let mut by = y1 + 1;
                while by >= y0 - 1 {
                    if blocks_tunnel(variant, chunk.get_block(bx as u32, by as u32, bz as u32)) {
                        found_fluid = true;
                        break 'fluid_scan;
                    }
                    if by != y0 - 1 && !on_shell {
                        by = y0;
                    }
                    by -= 1;
                }
                bz += 1;
            }
            bx += 1;
        }
        if found_fluid {
            step += 1;
            continue;
        }

        bx = x0;
        while bx < x1 {
            let nx: f64 = ((bx + target_chunk_x * 16) as f64 + 0.5 - x) / horizontal_radius;
            let mut bz = z0;
            while bz < z1 {
                let nz: f64 = ((bz + target_chunk_z * 16) as f64 + 0.5 - z) / horizontal_radius;
                if nx * nx + nz * nz >= 1.0 {
                    bz += 1;
                    continue;
                }

                let mut was_grass = false;
                let mut by = y1 - 1;
                while by >= y0 {
                    let ny: f64 = (by as f64 + 0.5 - y) / vertical_radius;
                    if ny <= -0.7 || nx * nx + ny * ny + nz * nz >= 1.0 {
                        by -= 1;
                        continue;
                    }

                    let id = chunk.get_block(bx as u32, (by + 1) as u32, bz as u32);
                    if id == Block::Grass {
                        was_grass = true;
                    }
                    if !is_carvable(variant, id) {
                        by -= 1;
                        continue;
                    }

                    match variant {
                        Variant::Overworld => {
                            if by < 10 {
                                chunk.set_block(
                                    bx as u32,
                                    (by + 1) as u32,
                                    bz as u32,
                                    Block::FlowingLava,
                                );
                            } else {
                                chunk.set_block(
                                    bx as u32,
                                    (by + 1) as u32,
                                    bz as u32,
                                    Block::Air,
                                );
                                if was_grass
                                    && chunk.get_block(bx as u32, by as u32, bz as u32)
                                        == Block::Dirt
                                {
                                    chunk.set_block(
                                        bx as u32,
                                        by as u32,
                                        bz as u32,
                                        Block::Grass,
                                    );
                                }
                            }
                        }
                        Variant::Nether => {
                            chunk.set_block(bx as u32, (by + 1) as u32, bz as u32, Block::Air);
                        }
                    }
                    by -= 1;
                }
                bz += 1;
            }
            bx += 1;
        }

        if is_room {
            return;
        }
        step += 1;
    }
}

fn blocks_tunnel(variant: Variant, id: Block) -> bool {
    match variant {
        Variant::Overworld => id == Block::StationaryWater,
        Variant::Nether => id == Block::FlowingLava || id == Block::StationaryLava,
    }
}

fn is_carvable(variant: Variant, id: Block) -> bool {
    let native: Block = match variant {
        Variant::Overworld => Block::Stone,
        Variant::Nether => Block::Netherrack,
    };
    id == native || id == Block::Dirt || id == Block::Grass
}

fn carve_room(
    variant: Variant,
    target_chunk_x: i32,
    target_chunk_z: i32,
    chunk: &mut Chunk,
    rand: &mut JavaRandom,
    x: f64,
    y: f64,
    z: f64,
) {
    let radius = 1.0 + rand.next_float() * 6.0;
    carve_tunnel(
        variant,
        target_chunk_x,
        target_chunk_z,
        chunk,
        rand,
        x,
        y,
        z,
        radius,
        0.0,
        0.0,
        -1,
        -1,
        0.5,
    );
}

fn carve_from_chunk(
    variant: Variant,
    target_chunk_x: i32,
    target_chunk_z: i32,
    chunk: &mut Chunk,
    rand: &mut JavaRandom,
    source_chunk_x: i32,
    source_chunk_z: i32,
) {
    let attempt_bound: i32 = match variant {
        Variant::Overworld => 40,
        Variant::Nether => 10,
    };
    let rarity: i32 = match variant {
        Variant::Overworld => 15,
        Variant::Nether => 5,
    };

    let first_roll = rand.next_int_bound(attempt_bound);
    let second_roll = rand.next_int_bound(first_roll + 1);
    let mut tunnel_count = rand.next_int_bound(second_roll + 1);
    if rand.next_int_bound(rarity) != 0 {
        tunnel_count = 0;
    }

    for _ in 0..tunnel_count as usize {
        let x: f64 = (source_chunk_x * 16 + rand.next_int_bound(16)) as f64;
        let y: f64 = match variant {
            Variant::Overworld => {
                let ceiling = rand.next_int_bound(120);
                rand.next_int_bound(ceiling + 8)
            }
            Variant::Nether => rand.next_int_bound(128),
        } as f64;
        let z: f64 = (source_chunk_z * 16 + rand.next_int_bound(16)) as f64;

        let mut systems: i32 = 1;
        if rand.next_int_bound(4) == 0 {
            carve_room(variant, target_chunk_x, target_chunk_z, chunk, rand, x, y, z);
            systems += rand.next_int_bound(4);
        }

        for _ in 0..systems as usize {
            let yaw = rand.next_float() * std::f32::consts::PI * 2.0;
            let pitch = (rand.next_float() - 0.5) * 2.0 / 8.0;
            let radius = rand.next_float() * 2.0 + rand.next_float();
            match variant {
                Variant::Overworld => carve_tunnel(
                    variant,
                    target_chunk_x,
                    target_chunk_z,
                    chunk,
                    rand,
                    x,
                    y,
                    z,
                    radius,
                    yaw,
                    pitch,
                    0,
                    0,
                    1.0,
                ),
                Variant::Nether => carve_tunnel(
                    variant,
                    target_chunk_x,
                    target_chunk_z,
                    chunk,
                    rand,
                    x,
                    y,
                    z,
                    radius * 2.0,
                    yaw,
                    pitch,
                    0,
                    0,
                    0.5,
                ),
            }
        }
    }
}

pub fn carve(variant: Variant, chunk: &mut Chunk, chunk_x: i32, chunk_z: i32, world_seed: i64) {
    let mut rand = JavaRandom::new(world_seed);
    let mult_x = (rand.next_long() / 2).wrapping_mul(2).wrapping_add(1);
    let mult_z = (rand.next_long() / 2).wrapping_mul(2).wrapping_add(1);

    let mut source_x = chunk_x - CHUNK_RADIUS;
    while source_x <= chunk_x + CHUNK_RADIUS {
        let mut source_z = chunk_z - CHUNK_RADIUS;
        while source_z <= chunk_z + CHUNK_RADIUS {
            let seed = ((source_x as i64).wrapping_mul(mult_x))
                .wrapping_add((source_z as i64).wrapping_mul(mult_z))
                ^ world_seed;
            rand.set_seed(seed);
            carve_from_chunk(variant, chunk_x, chunk_z, chunk, &mut rand, source_x, source_z);
            source_z += 1;
        }
        source_x += 1;
    }
}
