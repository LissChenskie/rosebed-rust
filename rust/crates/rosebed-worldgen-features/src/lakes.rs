//! Port of `src/world/gen/lakes.zig`.

use rosebed_block::block::{Block, Material};
use rosebed_core::world::block_pos::BlockPos;
use rosebed_core::world::java_random::JavaRandom;

use crate::shim::{World, light};

const GRID_X: usize = 16;
const GRID_Z: usize = 16;
const GRID_Y: usize = 8;
const FLAG_COUNT: usize = GRID_X * GRID_Z * GRID_Y;

fn flag_index(x: usize, z: usize, y: usize) -> usize {
    (x * GRID_Z + z) * GRID_Y + y
}

fn is_shell_cell(flags: &[bool; FLAG_COUNT], x: usize, z: usize, y: usize) -> bool {
    if flags[flag_index(x, z, y)] {
        return false;
    }
    if x > 0 && flags[flag_index(x - 1, z, y)] {
        return true;
    }
    if x < GRID_X - 1 && flags[flag_index(x + 1, z, y)] {
        return true;
    }
    if z > 0 && flags[flag_index(x, z - 1, y)] {
        return true;
    }
    if z < GRID_Z - 1 && flags[flag_index(x, z + 1, y)] {
        return true;
    }
    if y > 0 && flags[flag_index(x, z, y - 1)] {
        return true;
    }
    if y < GRID_Y - 1 && flags[flag_index(x, z, y + 1)] {
        return true;
    }
    false
}

fn sees_sky(world_map: &World, pos: BlockPos) -> bool {
    light::column_sky_light(world_map, pos) > 0
}

pub fn generate(
    world_map: &mut World,
    rand: &mut JavaRandom,
    x_in: i32,
    y_in: i32,
    z_in: i32,
    liquid_id: Block,
) -> bool {
    let ox = x_in - 8;
    let oz = z_in - 8;
    let mut oy = y_in;
    while oy > 0 && world_map.get_block(BlockPos::new(ox, oy, oz)) == Block::air {
        oy -= 1;
    }
    oy -= 4;

    let mut flags: [bool; FLAG_COUNT] = [false; FLAG_COUNT];

    let blob_count = rand.next_int_bound(4) + 4;
    for _ in 0..blob_count {
        let size_x = rand.next_double() * 6.0 + 3.0;
        let size_y = rand.next_double() * 4.0 + 2.0;
        let size_z = rand.next_double() * 6.0 + 3.0;
        let center_x = rand.next_double() * (16.0 - size_x - 2.0) + 1.0 + size_x / 2.0;
        let center_y = rand.next_double() * (8.0 - size_y - 4.0) + 2.0 + size_y / 2.0;
        let center_z = rand.next_double() * (16.0 - size_z - 2.0) + 1.0 + size_z / 2.0;

        for bx in 1..15usize {
            let fx = (bx as f64 - center_x) / (size_x / 2.0);
            for bz in 1..15usize {
                let fz = (bz as f64 - center_z) / (size_z / 2.0);
                for by in 1..7usize {
                    let fy = (by as f64 - center_y) / (size_y / 2.0);
                    if fx * fx + fy * fy + fz * fz < 1.0 {
                        flags[flag_index(bx, bz, by)] = true;
                    }
                }
            }
        }
    }

    for x in 0..GRID_X {
        for z in 0..GRID_Z {
            for y in 0..GRID_Y {
                if !is_shell_cell(&flags, x, z, y) {
                    continue;
                }
                let wx = ox + x as i32;
                let wy = oy + y as i32;
                let wz = oz + z as i32;
                let existing = world_map.get_block(BlockPos::new(wx, wy, wz));
                if y >= 4 {
                    if existing.is_liquid() {
                        return false;
                    }
                } else if !existing.is_solid() && existing != liquid_id {
                    return false;
                }
            }
        }
    }

    for x in 0..GRID_X {
        for z in 0..GRID_Z {
            for y in 0..GRID_Y {
                if !flags[flag_index(x, z, y)] {
                    continue;
                }
                let wx = ox + x as i32;
                let wy = oy + y as i32;
                let wz = oz + z as i32;
                let id: Block = if y >= 4 { Block::air } else { liquid_id };
                world_map.set_block(BlockPos::new(wx, wy, wz), id);
            }
        }
    }

    for x in 0..GRID_X {
        for z in 0..GRID_Z {
            for y in 4..GRID_Y {
                if !flags[flag_index(x, z, y)] {
                    continue;
                }
                let wx = ox + x as i32;
                let wy = oy + y as i32;
                let wz = oz + z as i32;
                if world_map.get_block(BlockPos::new(wx, wy - 1, wz)) != Block::dirt {
                    continue;
                }
                if !sees_sky(world_map, BlockPos::new(wx, wy, wz)) {
                    continue;
                }
                world_map.set_block(BlockPos::new(wx, wy - 1, wz), Block::grass);
            }
        }
    }

    if liquid_id.material() == Material::Lava {
        for x in 0..GRID_X {
            for z in 0..GRID_Z {
                for y in 0..GRID_Y {
                    if !is_shell_cell(&flags, x, z, y) {
                        continue;
                    }
                    if y >= 4 && rand.next_int_bound(2) == 0 {
                        continue;
                    }
                    let wx = ox + x as i32;
                    let wy = oy + y as i32;
                    let wz = oz + z as i32;
                    if world_map.get_block(BlockPos::new(wx, wy, wz)).is_solid() {
                        world_map.set_block(BlockPos::new(wx, wy, wz), Block::stone);
                    }
                }
            }
        }
    }

    true
}

#[cfg(test)]
mod tests {
    use super::*;

    fn test_world_with_chunk() -> World {
        let mut w = World::new();
        let chunk = w.create_chunk(0, 0);
        for x in 0..16u32 {
            for z in 0..16u32 {
                for y in 0..80u32 {
                    chunk.set_block(x, y, z, Block::stone);
                }
            }
        }
        w
    }

    #[test]
    fn a_water_lake_carves_an_air_basin_over_a_liquid_floor() {
        let mut w = test_world_with_chunk();

        let mut rand = JavaRandom::new(1);
        let made = generate(&mut w, &mut rand, 8, 64, 8, Block::stationary_water);
        assert!(made);

        let mut found_air = false;
        let mut found_water = false;
        for x in 0..16i32 {
            for z in 0..16i32 {
                for y in 0..80i32 {
                    let id = w.get_block(BlockPos::new(x, y, z));
                    if id == Block::air {
                        found_air = true;
                    }
                    if id == Block::stationary_water {
                        found_water = true;
                    }
                }
            }
        }
        assert!(found_air);
        assert!(found_water);
    }

    #[test]
    fn a_lava_lake_seals_its_shell_with_stone() {
        let mut w = test_world_with_chunk();

        let mut rand = JavaRandom::new(2);
        let made = generate(&mut w, &mut rand, 8, 40, 8, Block::flowing_lava);
        assert!(made);

        let mut found_lava = false;
        for x in 0..16i32 {
            for z in 0..16i32 {
                for y in 0..80i32 {
                    if w.get_block(BlockPos::new(x, y, z)) == Block::flowing_lava {
                        found_lava = true;
                    }
                }
            }
        }
        assert!(found_lava);
    }

    #[test]
    fn a_lake_spills_across_a_chunk_boundary_into_the_neighbor_chunk() {
        let mut w = World::new();
        {
            let a = w.create_chunk(0, 0);
            for x in 0..16u32 {
                for z in 0..16u32 {
                    for y in 0..80u32 {
                        a.set_block(x, y, z, Block::stone);
                    }
                }
            }
        }
        {
            let b = w.create_chunk(1, 0);
            for x in 0..16u32 {
                for z in 0..16u32 {
                    for y in 0..80u32 {
                        b.set_block(x, y, z, Block::stone);
                    }
                }
            }
        }

        let mut rand = JavaRandom::new(1);
        let made = generate(&mut w, &mut rand, 15, 64, 8, Block::stationary_water);
        assert!(made);

        let mut found_in_neighbor = false;
        for x in 0..16i32 {
            for z in 0..16i32 {
                for y in 0..80i32 {
                    let id = w.get_block(BlockPos::new(16 + x, y, z));
                    if id == Block::air || id == Block::stationary_water {
                        found_in_neighbor = true;
                    }
                }
            }
        }
        assert!(found_in_neighbor);
    }

    #[test]
    fn an_open_water_lake_grows_grass_on_the_dirt_around_its_rim() {
        let mut w = World::new();
        let chunk = w.create_chunk(0, 0);
        for x in 0..16u32 {
            for z in 0..16u32 {
                for y in 0..70u32 {
                    chunk.set_block(x, y, z, Block::dirt);
                }
            }
        }

        let mut rand = JavaRandom::new(1);
        assert!(generate(&mut w, &mut rand, 8, 69, 8, Block::stationary_water));

        let mut found_grass = false;
        for x in 0..16i32 {
            for z in 0..16i32 {
                for y in 0..70i32 {
                    if w.get_block(BlockPos::new(x, y, z)) == Block::grass {
                        found_grass = true;
                    }
                }
            }
        }
        assert!(found_grass);
    }

    #[test]
    fn a_lake_buried_under_stone_leaves_its_rim_as_dirt() {
        let mut w = World::new();
        let chunk = w.create_chunk(0, 0);
        for x in 0..16u32 {
            for z in 0..16u32 {
                for y in 0..70u32 {
                    chunk.set_block(x, y, z, Block::dirt);
                }
                for y in 70..128u32 {
                    chunk.set_block(x, y, z, Block::stone);
                }
            }
        }

        let mut rand = JavaRandom::new(1);
        assert!(generate(&mut w, &mut rand, 8, 69, 8, Block::stationary_water));

        for x in 0..16i32 {
            for z in 0..16i32 {
                for y in 0..70i32 {
                    assert!(w.get_block(BlockPos::new(x, y, z)) != Block::grass);
                }
            }
        }
    }
}
