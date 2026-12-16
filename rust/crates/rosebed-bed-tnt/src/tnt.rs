//! Port of `src/world/tnt.zig`.
//!
//! TNT ignition: redstone power primes the block, which is then replaced by
//! air and queued in `World.primed` for the tick loop to turn into an entity.

use rosebed_core::world::block_pos::BlockPos;
use rosebed_core::world::java_random::JavaRandom;

use crate::shims::assets;
use crate::shims::block::Block;
use crate::shims::redstone;
use crate::shims::world::{PrimedTnt, World};

pub const FUSE_TICKS: i32 = 80;
pub const LIT_BIT: u8 = 1;
pub const FUSE_VOLUME: f32 = 1.0;
pub const FUSE_PITCH: f32 = 1.0;

/// `metadata` is Zig's `u4`.
pub fn is_lit(metadata: u8) -> bool {
    metadata & LIT_BIT != 0
}

pub fn mark_lit(world_map: &mut World, pos: BlockPos) {
    if world_map.get_block(pos) != Block::tnt {
        return;
    }
    let metadata = world_map.get_block_metadata(pos);
    world_map.set_block_metadata(pos, metadata | LIT_BIT);
}

/// Zig's `std.mem.Allocator.Error!void` is infallible in Rust: `Vec` grows by
/// aborting on out-of-memory.
pub fn prime(world_map: &mut World, pos: BlockPos, fuse: i32) {
    world_map.primed.push(PrimedTnt { pos, fuse });
}

pub fn prime_by_player(world_map: &mut World, pos: BlockPos) {
    prime(world_map, pos, FUSE_TICKS);
    world_map.play_sound_effect(
        pos.center(),
        assets::sounds::random::fuse,
        FUSE_VOLUME,
        FUSE_PITCH,
    );
}

pub fn prime_by_explosion(world_map: &mut World, pos: BlockPos, rand: &mut JavaRandom) {
    let shortened = rand.next_int_bound(FUSE_TICKS / 4) + FUSE_TICKS / 8;
    prime(world_map, pos, shortened);
}

pub fn on_block_added(world_map: &mut World, pos: BlockPos) {
    if !redstone::is_block_indirectly_getting_powered(world_map, pos) {
        return;
    }
    prime_by_player(world_map, pos);
    world_map.set_block_with_notify(pos, Block::air);
}

pub fn on_neighbor_change(world_map: &mut World, pos: BlockPos, source: Block) {
    if !redstone::can_provide_power(source) {
        return;
    }
    on_block_added(world_map, pos);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::shims::block::Block;
    use crate::shims::testing::flat_world;

    #[test]
    fn redstone_power_beside_a_stick_of_tnt_lights_it_and_takes_the_block_away() {
        let mut w = flat_world(1);

        w.set_block_with_notify(BlockPos::new(8, 2, 8), Block::tnt);
        w.set_block_with_notify(BlockPos::new(9, 2, 8), Block::torch_redstone_on);

        assert_eq!(1, w.primed.len());
        assert_eq!(FUSE_TICKS, w.primed[0].fuse);
        assert_eq!(Block::air, w.get_block(BlockPos::new(8, 2, 8)));
    }

    #[test]
    fn a_blast_shortens_the_fuse_of_the_tnt_it_reaches() {
        let mut w = flat_world(1);
        let mut rand = JavaRandom::new(0);

        prime_by_explosion(&mut w, BlockPos::new(4, 2, 4), &mut rand);

        let lit = w.primed[0];
        assert!(lit.fuse >= FUSE_TICKS / 8);
        assert!(lit.fuse < FUSE_TICKS / 4 + FUSE_TICKS / 8);
    }
}
