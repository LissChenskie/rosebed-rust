//! PORT-STUB: stands in for `src/world/random_tick.zig`.
//!
//! `block.zig` only takes the addresses of these callbacks for several block
//! registry entries; no block test invokes them. Each function here is a no-op
//! with the same signature as its Zig counterpart
//! (`fn (*World, BlockPos, Block) std.mem.Allocator.Error!void`).
//!
//! Replace each stub with the real port of the corresponding `random_tick.zig`
//! function and give [`crate::world::WorldAccess`] the methods they need.

use rosebed_core::world::block_pos::BlockPos;

use crate::block::Block;
use crate::world::WorldAccess;

pub fn tick_grass(_world: &mut dyn WorldAccess, _pos: BlockPos, _block: Block) {}

pub fn tick_sapling(_world: &mut dyn WorldAccess, _pos: BlockPos, _block: Block) {}

pub fn tick_stalk(_world: &mut dyn WorldAccess, _pos: BlockPos, _block: Block) {}

pub fn tick_mushroom(_world: &mut dyn WorldAccess, _pos: BlockPos, _block: Block) {}

pub fn tick_plant(_world: &mut dyn WorldAccess, _pos: BlockPos, _block: Block) {}

pub fn melt_ice(_world: &mut dyn WorldAccess, _pos: BlockPos, _block: Block) {}

pub fn melt_snow(_world: &mut dyn WorldAccess, _pos: BlockPos, _block: Block) {}
