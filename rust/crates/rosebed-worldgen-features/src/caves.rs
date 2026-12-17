//! Port of `src/world/gen/caves.zig`.

use rosebed_block::block::Block;
use rosebed_core::math::util;
use rosebed_core::world::java_random::JavaRandom;

use crate::shim::Chunk;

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

    for step in start_step..total_steps {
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
            continue;
        }

        let dx = x - center_x;
        let dz = z - center_z;
        let remaining: f64 = (total_steps - step) as f64;
        // Zig evaluates `radius + 2.0 + 16.0` in f32 and widens the result.
        let max_dist: f64 = (radius + 2.0 + 16.0) as f64;
        if dx * dx + dz * dz - remaining * remaining > max_dist * max_dist {
            return;
        }

        if x < center_x - 16.0 - horizontal_radius * 2.0
            || z < center_z - 16.0 - horizontal_radius * 2.0
            || x > center_x + 16.0 + horizontal_radius * 2.0
            || z > center_z + 16.0 + horizontal_radius * 2.0
        {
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
        'fluid_scan: for bx in x0..x1 {
            for bz in z0..z1 {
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
            }
        }
        if found_fluid {
            continue;
        }

        for bx in x0..x1 {
            let nx: f64 = ((bx + target_chunk_x * 16) as f64 + 0.5 - x) / horizontal_radius;
            for bz in z0..z1 {
                let nz: f64 = ((bz + target_chunk_z * 16) as f64 + 0.5 - z) / horizontal_radius;
                if nx * nx + nz * nz >= 1.0 {
                    continue;
                }

                let mut was_grass = false;
                for by in (y0..y1).rev() {
                    let ny: f64 = (by as f64 + 0.5 - y) / vertical_radius;
                    if ny <= -0.7 || nx * nx + ny * ny + nz * nz >= 1.0 {
                        continue;
                    }

                    let id = chunk.get_block(bx as u32, (by + 1) as u32, bz as u32);
                    if id == Block::grass {
                        was_grass = true;
                    }
                    if !is_carvable(variant, id) {
                        continue;
                    }

                    match variant {
                        Variant::Overworld => {
                            if by < 10 {
                                chunk.set_block(
                                    bx as u32,
                                    (by + 1) as u32,
                                    bz as u32,
                                    Block::flowing_lava,
                                );
                            } else {
                                chunk.set_block(bx as u32, (by + 1) as u32, bz as u32, Block::air);
                                if was_grass
                                    && chunk.get_block(bx as u32, by as u32, bz as u32)
                                        == Block::dirt
                                {
                                    chunk.set_block(bx as u32, by as u32, bz as u32, Block::grass);
                                }
                            }
                        }
                        Variant::Nether => {
                            chunk.set_block(bx as u32, (by + 1) as u32, bz as u32, Block::air);
                        }
                    }
                }
            }
        }

        if is_room {
            return;
        }
    }
}

fn blocks_tunnel(variant: Variant, id: Block) -> bool {
    match variant {
        Variant::Overworld => id == Block::stationary_water,
        Variant::Nether => id == Block::flowing_lava || id == Block::stationary_lava,
    }
}

fn is_carvable(variant: Variant, id: Block) -> bool {
    let native: Block = match variant {
        Variant::Overworld => Block::stone,
        Variant::Nether => Block::netherrack,
    };
    id == native || id == Block::dirt || id == Block::grass
}

#[allow(clippy::too_many_arguments)]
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
    // Drawn before the call: passing `rand` as an argument and also calling it
    // in a later argument would borrow it mutably twice.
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

    // The nested `nextIntBound` calls are hoisted into locals because Rust
    // cannot borrow `rand` mutably twice in one expression; the draw order is
    // the same as the Zig original's innermost-first evaluation.
    let inner = rand.next_int_bound(attempt_bound) + 1;
    let outer = rand.next_int_bound(inner) + 1;
    let mut tunnel_count = rand.next_int_bound(outer);
    if rand.next_int_bound(rarity) != 0 {
        tunnel_count = 0;
    }

    for _ in 0..tunnel_count {
        let x: f64 = (source_chunk_x * 16 + rand.next_int_bound(16)) as f64;
        let y: f64 = match variant {
            Variant::Overworld => {
                let bound = rand.next_int_bound(120) + 8;
                rand.next_int_bound(bound)
            }
            Variant::Nether => rand.next_int_bound(128),
        } as f64;
        let z: f64 = (source_chunk_z * 16 + rand.next_int_bound(16)) as f64;

        let mut systems: i32 = 1;
        if rand.next_int_bound(4) == 0 {
            carve_room(variant, target_chunk_x, target_chunk_z, chunk, rand, x, y, z);
            systems += rand.next_int_bound(4);
        }

        for _ in 0..systems {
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

    for source_x in (chunk_x - CHUNK_RADIUS)..=(chunk_x + CHUNK_RADIUS) {
        for source_z in (chunk_z - CHUNK_RADIUS)..=(chunk_z + CHUNK_RADIUS) {
            let seed = ((source_x as i64).wrapping_mul(mult_x)
                .wrapping_add((source_z as i64).wrapping_mul(mult_z)))
                ^ world_seed;
            rand.set_seed(seed);
            carve_from_chunk(variant, chunk_x, chunk_z, chunk, &mut rand, source_x, source_z);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn carving_a_chunk_doesnt_crash_and_can_remove_some_solid_blocks() {
        let mut chunk = Chunk::init(0, 0);
        for x in 0..16u32 {
            for z in 0..16u32 {
                for y in 0..80u32 {
                    chunk.set_block(x, y, z, Block::stone);
                }
            }
        }

        let mut solid_before: usize = 0;
        for x in 0..16u32 {
            for z in 0..16u32 {
                for y in 0..80u32 {
                    if chunk.get_block(x, y, z) != Block::air {
                        solid_before += 1;
                    }
                }
            }
        }

        carve(Variant::Overworld, &mut chunk, 0, 0, 12345);

        let mut solid_after: usize = 0;
        for x in 0..16u32 {
            for z in 0..16u32 {
                for y in 0..80u32 {
                    if chunk.get_block(x, y, z) != Block::air {
                        solid_after += 1;
                    }
                }
            }
        }

        assert!(solid_after <= solid_before);
    }

    #[test]
    fn hell_caves_eat_netherrack_and_never_leave_a_lava_floor_behind() {
        let mut chunk = Chunk::init(0, 0);
        for x in 0..16u32 {
            for z in 0..16u32 {
                for y in 1..120u32 {
                    chunk.set_block(x, y, z, Block::netherrack);
                }
            }
        }

        carve(Variant::Nether, &mut chunk, 0, 0, 12345);

        let mut carved: usize = 0;
        for x in 0..16u32 {
            for z in 0..16u32 {
                for y in 1..120u32 {
                    let id = chunk.get_block(x, y, z);
                    assert!(id == Block::netherrack || id == Block::air);
                    if id == Block::air {
                        carved += 1;
                    }
                }
            }
        }
        assert!(carved > 0);
    }

    #[test]
    fn the_overworld_carver_leaves_netherrack_alone_and_the_hell_carver_leaves_stone_alone() {
        let mut netherrack_chunk = Chunk::init(0, 0);
        let mut stone_chunk = Chunk::init(0, 0);
        for x in 0..16u32 {
            for z in 0..16u32 {
                for y in 1..120u32 {
                    netherrack_chunk.set_block(x, y, z, Block::netherrack);
                    stone_chunk.set_block(x, y, z, Block::stone);
                }
            }
        }

        carve(Variant::Overworld, &mut netherrack_chunk, 0, 0, 12345);
        carve(Variant::Nether, &mut stone_chunk, 0, 0, 12345);

        for x in 0..16u32 {
            for z in 0..16u32 {
                for y in 1..120u32 {
                    assert_eq!(Block::netherrack, netherrack_chunk.get_block(x, y, z));
                    assert_eq!(Block::stone, stone_chunk.get_block(x, y, z));
                }
            }
        }
    }

    #[test]
    fn the_same_seed_and_chunk_position_carve_identical_caves() {
        let mut chunk_a = Chunk::init(2, -1);
        let mut chunk_b = Chunk::init(2, -1);
        for x in 0..16u32 {
            for z in 0..16u32 {
                for y in 0..100u32 {
                    chunk_a.set_block(x, y, z, Block::stone);
                    chunk_b.set_block(x, y, z, Block::stone);
                }
            }
        }

        carve(Variant::Overworld, &mut chunk_a, 2, -1, 777);
        carve(Variant::Overworld, &mut chunk_b, 2, -1, 777);

        for x in 0..16u32 {
            for z in 0..16u32 {
                for y in 0..100u32 {
                    assert_eq!(chunk_a.get_block(x, y, z), chunk_b.get_block(x, y, z));
                }
            }
        }
    }
}
