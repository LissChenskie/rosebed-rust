//! Port of `src/game/bed.zig`.
//!
//! Blowing up a bed: clear the pillow half, clear the other half if it is
//! still a bed, then detonate at the pillow's centre.

use rosebed_core::math::Vec3;
use rosebed_core::world::block_pos::BlockPos;

use crate::shims::block::{self, Block};
use crate::shims::explosion;
use crate::shims::level::Level;

pub const OCCUPIED_LINE: &str = "This bed is occupied";
pub const NO_SLEEP_LINE: &str = "You can only sleep at night";

const BLAST_SIZE: f32 = 5.0;
const BLAST_IS_FLAMING: bool = true;

/// Drops the Zig allocator parameter; `metadata` is Zig's `u4`. `!void`
/// becomes infallible because the only error source was allocation, which Rust
/// handles by aborting.
pub fn blow_up(level: &mut Level, pillow: [i32; 3], metadata: u8) {
    let mut x = pillow[0];
    let mut z = pillow[2];
    level
        .world_map
        .set_block_with_notify(BlockPos::new(x, pillow[1], z), Block::air);

    let step = block::bed_step(block::bed_facing(metadata));
    x += step[0];
    z += step[1];
    if level.world_map.get_block(BlockPos::new(x, pillow[1], z)) == Block::bed {
        level
            .world_map
            .set_block_with_notify(BlockPos::new(x, pillow[1], z), Block::air);
    }

    explosion::detonate(
        &mut level.entities,
        &mut level.world_map,
        &level.roster,
        Vec3::new(
            (x as f32 + 0.5) as f64,
            (pillow[1] as f32 + 0.5) as f64,
            (z as f32 + 0.5) as f64,
        ),
        BLAST_SIZE,
        BLAST_IS_FLAMING,
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::shims::block::Block;
    use crate::shims::level::Entities;
    use crate::shims::testing::flat_world;

    fn stone_count(level: &Level) -> usize {
        let mut count = 0;
        for x in 0..16 {
            for z in 0..16 {
                for y in 0..3 {
                    if level.world_map.get_block(BlockPos::new(x, y, z)) == Block::stone {
                        count += 1;
                    }
                }
            }
        }
        count
    }

    #[test]
    fn blowing_up_a_bed_clears_both_halves_and_carves_the_blast() {
        let mut level = Level {
            world_map: flat_world(3),
            entities: Entities::default(),
            roster: Vec::new(),
        };
        level
            .world_map
            .set_block_and_metadata_with_notify(BlockPos::new(8, 3, 8), Block::bed, 0);
        level
            .world_map
            .set_block_and_metadata_with_notify(BlockPos::new(8, 3, 9), Block::bed, 0);

        let before = stone_count(&level);
        blow_up(&mut level, [8, 3, 8], 0);

        assert_eq!(Block::air, level.world_map.get_block(BlockPos::new(8, 3, 8)));
        assert_eq!(Block::air, level.world_map.get_block(BlockPos::new(8, 3, 9)));
        assert!(
            stone_count(&level) < before,
            "the blast should destroy floor blocks"
        );
    }
}
