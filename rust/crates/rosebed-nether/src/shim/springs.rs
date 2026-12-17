//! PORT-STUB: `springs.generateHell`, extracted from
//! `src/world/gen/springs.zig`.
//!
//! `rosebed-worldgen-features` has the real port, but `generate_hell` takes
//! that crate's concrete local `World` shim, so it cannot be called with this
//! crate's world. The overworld `generate` is not included because
//! `NetherGenerator` only places hell springs.

use rosebed_core::world::block_pos::BlockPos;

use crate::shim::block::Block;
use crate::shim::world::World;

pub fn generate_hell(world: &mut World, pos: BlockPos, liquid_id: Block) {
    if world.get_block(pos.offset(0, 1, 0)) != Block::netherrack {
        return;
    }

    let current = world.get_block(pos);
    if current != Block::air && current != Block::netherrack {
        return;
    }

    let mut netherrack_sides: u32 = 0;
    let mut open_sides: u32 = 0;
    for (dx, dy, dz) in [(-1, 0, 0), (1, 0, 0), (0, 0, -1), (0, 0, 1), (0, -1, 0)] {
        let neighbor = world.get_block(pos.offset(dx, dy, dz));
        if neighbor == Block::netherrack {
            netherrack_sides += 1;
        }
        if neighbor == Block::air {
            open_sides += 1;
        }
    }

    if netherrack_sides != 4 || open_sides != 1 {
        return;
    }

    world.scheduled_updates_are_immediate = true;
    world.set_block_with_notify(pos, liquid_id);
    world.scheduled_updates_are_immediate = false;
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::shim::block::Material;

    fn netherrack_world_with_opening(opening: [i32; 3]) -> World {
        let mut world = World::new();
        for chunk_x in -1..=1 {
            for chunk_z in -1..=1 {
                let chunk = world.create_chunk(chunk_x, chunk_z);
                for x in 0..16u32 {
                    for z in 0..16u32 {
                        for y in 30..40u32 {
                            chunk.set_block(x, y, z, Block::netherrack);
                        }
                    }
                }
            }
        }
        world.set_block(BlockPos::new(8, 35, 8), Block::air);
        world.set_block(
            BlockPos::new(opening[0], opening[1], opening[2]),
            Block::air,
        );
        world
    }

    #[test]
    fn a_hell_springs_lava_flows_into_the_opening_immediately() {
        let mut world = netherrack_world_with_opening([8, 34, 8]);

        generate_hell(&mut world, BlockPos::new(8, 35, 8), Block::flowing_lava);

        assert_eq!(
            Material::Lava,
            world.get_block(BlockPos::new(8, 34, 8)).material()
        );
    }
}
