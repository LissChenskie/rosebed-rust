//! Port of `src/world/gen/springs.zig`.

use rosebed_block::block::Block;
use rosebed_core::world::block_pos::BlockPos;

use crate::shim::World;

pub fn generate(world_map: &mut World, pos: BlockPos, liquid_id: Block) {
    if world_map.get_block(pos.offset(0, 1, 0)) != Block::stone {
        return;
    }
    if world_map.get_block(pos.offset(0, -1, 0)) != Block::stone {
        return;
    }

    let current = world_map.get_block(pos);
    if current != Block::air && current != Block::stone {
        return;
    }

    let mut stone_sides: u32 = 0;
    let mut open_sides: u32 = 0;
    for [dx, dz] in [[-1, 0], [1, 0], [0, -1], [0, 1]] {
        let neighbor = world_map.get_block(pos.offset(dx, 0, dz));
        if neighbor == Block::stone {
            stone_sides += 1;
        }
        if neighbor == Block::air {
            open_sides += 1;
        }
    }

    if stone_sides != 3 || open_sides != 1 {
        return;
    }

    world_map.scheduled_updates_are_immediate = true;
    world_map.set_block_with_notify(pos, liquid_id);
    world_map.scheduled_updates_are_immediate = false;
}

pub fn generate_hell(world_map: &mut World, pos: BlockPos, liquid_id: Block) {
    if world_map.get_block(pos.offset(0, 1, 0)) != Block::netherrack {
        return;
    }

    let current = world_map.get_block(pos);
    if current != Block::air && current != Block::netherrack {
        return;
    }

    let mut netherrack_sides: u32 = 0;
    let mut open_sides: u32 = 0;
    for [dx, dy, dz] in [[-1, 0, 0], [1, 0, 0], [0, 0, -1], [0, 0, 1], [0, -1, 0]] {
        let neighbor = world_map.get_block(pos.offset(dx, dy, dz));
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

    world_map.scheduled_updates_are_immediate = true;
    world_map.set_block_with_notify(pos, liquid_id);
    world_map.scheduled_updates_are_immediate = false;
}

#[cfg(test)]
mod tests {
    use super::*;
    use rosebed_block::block::Material;

    fn stone_world_with_opening(opening_x: i32, opening_z: i32) -> World {
        let mut w = World::new();
        for chunk_x in -1..=1 {
            for chunk_z in -1..=1 {
                let chunk = w.create_chunk(chunk_x, chunk_z);
                for x in 0..16u32 {
                    for z in 0..16u32 {
                        for y in 30..40u32 {
                            chunk.set_block(x, y, z, Block::stone);
                        }
                    }
                }
            }
        }
        w.set_block(BlockPos::new(8, 35, 8), Block::air);
        w.set_block(BlockPos::new(opening_x, 35, opening_z), Block::air);
        w
    }

    #[test]
    #[ignore = "needs fluid.zig spreading: the World shim only places blocks, so the spring does not flow"]
    fn a_water_spring_has_already_run_its_course_when_generation_returns() {
        let mut w = stone_world_with_opening(9, 8);
        for y in 30..35 {
            w.set_block(BlockPos::new(9, y, 8), Block::air);
        }

        generate(&mut w, BlockPos::new(8, 35, 8), Block::flowing_water);

        assert_eq!(Material::Water, w.get_block(BlockPos::new(9, 30, 8)).material());
        assert_eq!(0, w.scheduled.len());
        assert!(!w.scheduled_updates_are_immediate);
    }

    #[test]
    #[ignore = "needs fluid.zig spreading: the World shim only places blocks, so the spring does not flow"]
    fn a_lava_spring_has_already_run_its_course_when_generation_returns() {
        let mut w = stone_world_with_opening(9, 8);
        for y in 30..35 {
            w.set_block(BlockPos::new(9, y, 8), Block::air);
        }

        generate(&mut w, BlockPos::new(8, 35, 8), Block::flowing_lava);

        assert_eq!(Material::Lava, w.get_block(BlockPos::new(9, 30, 8)).material());
        assert_eq!(0, w.scheduled.len());
    }

    fn netherrack_world_with_opening(opening: [i32; 3]) -> World {
        let mut w = World::new();
        for chunk_x in -1..=1 {
            for chunk_z in -1..=1 {
                let chunk = w.create_chunk(chunk_x, chunk_z);
                for x in 0..16u32 {
                    for z in 0..16u32 {
                        for y in 30..40u32 {
                            chunk.set_block(x, y, z, Block::netherrack);
                        }
                    }
                }
            }
        }
        w.set_block(BlockPos::new(8, 35, 8), Block::air);
        w.set_block(BlockPos::new(opening[0], opening[1], opening[2]), Block::air);
        w
    }

    #[test]
    fn a_hell_lava_spring_forms_in_netherrack_with_a_single_opening_on_a_side_or_below() {
        let mut beside = netherrack_world_with_opening([9, 35, 8]);
        generate_hell(&mut beside, BlockPos::new(8, 35, 8), Block::flowing_lava);
        assert_eq!(Material::Lava, beside.get_block(BlockPos::new(8, 35, 8)).material());

        let mut below = netherrack_world_with_opening([8, 34, 8]);
        generate_hell(&mut below, BlockPos::new(8, 35, 8), Block::flowing_lava);
        assert_eq!(Material::Lava, below.get_block(BlockPos::new(8, 35, 8)).material());
    }

    #[test]
    fn a_hell_lava_spring_needs_netherrack_overhead_and_only_one_way_out() {
        let mut two_open = netherrack_world_with_opening([9, 35, 8]);
        two_open.set_block(BlockPos::new(7, 35, 8), Block::air);
        generate_hell(&mut two_open, BlockPos::new(8, 35, 8), Block::flowing_lava);
        assert_eq!(Block::air, two_open.get_block(BlockPos::new(8, 35, 8)));

        let mut uncapped = netherrack_world_with_opening([9, 35, 8]);
        uncapped.set_block(BlockPos::new(8, 36, 8), Block::air);
        generate_hell(&mut uncapped, BlockPos::new(8, 35, 8), Block::flowing_lava);
        assert_eq!(Block::air, uncapped.get_block(BlockPos::new(8, 35, 8)));

        let mut stone = stone_world_with_opening(9, 8);
        generate_hell(&mut stone, BlockPos::new(8, 35, 8), Block::flowing_lava);
        assert_eq!(Block::air, stone.get_block(BlockPos::new(8, 35, 8)));
    }
}
