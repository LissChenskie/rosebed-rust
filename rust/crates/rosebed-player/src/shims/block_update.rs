// PORT-STUB: minimal stand-in for `src/world/block_update.zig`.
//!
//! `rosebed-block-update` is the real port, but its `set_bed_occupied` and
//! `bed_respawn_spot` still take its own `shims::world::World` (a separate
//! container built on `rosebed-chunk`/`rosebed-block`), not `rosebed-world`'s
//! `World`, and `rosebed-world`'s `behavior_shims::block_update` has no bed
//! helpers either. Only the two bed helpers Player.zig calls are extracted
//! here.

use rosebed_core::world::block_pos::BlockPos;

use super::world::World;
use rosebed_block::block::{self, Block};

pub fn set_bed_occupied(world_map: &mut World, pos: BlockPos, occupied: bool) -> Result<(), ()> {
    let metadata = world_map.get_block_metadata(pos);
    world_map.set_block_metadata_with_notify(pos, block::bed_occupied(metadata, occupied));
    Ok(())
}

pub fn bed_respawn_spot(world_map: &World, pos: BlockPos, skip: i32) -> Option<[i32; 3]> {
    if world_map.get_block(pos) != Block::bed {
        return None;
    }

    let step = block::bed_step(block::bed_facing(world_map.get_block_metadata(pos)));
    let mut remaining = skip;

    let mut ring: i32 = 0;
    while ring <= 1 {
        let from_x = pos.x - step[0] * ring - 1;
        let from_z = pos.z - step[1] * ring - 1;

        let mut sx = from_x;
        while sx <= from_x + 2 {
            let mut sz = from_z;
            while sz <= from_z + 2 {
                if world_map
                    .get_block(BlockPos::new(sx, pos.y - 1, sz))
                    .is_opaque_cube()
                    && world_map.get_block(BlockPos::new(sx, pos.y, sz)) == Block::air
                    && world_map.get_block(BlockPos::new(sx, pos.y + 1, sz)) == Block::air
                {
                    if remaining <= 0 {
                        return Some([sx, pos.y, sz]);
                    }
                    remaining -= 1;
                }
                sz += 1;
            }
            sx += 1;
        }
        ring += 1;
    }

    None
}
