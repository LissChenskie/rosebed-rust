//! PORT-STUB: stands in for `src/world/farming.zig`.
//!
//! `block.zig` only takes the addresses of these callbacks for the `crops` and
//! `farmland` entries of the block registry; no block test invokes them. Each
//! function here is a no-op with the same signature as its Zig counterpart
//! (`fn (*World, BlockPos, Block) std.mem.Allocator.Error!void`).
//!
//! Replace each stub with the real port of the corresponding `farming.zig`
//! function and give [`crate::world::WorldAccess`] the methods they need.

use rosebed_core::world::block_pos::BlockPos;

use crate::block::Block;
use crate::world::WorldAccess;

pub fn tick_crops(_world: &mut dyn WorldAccess, _pos: BlockPos, _block: Block) {}

pub fn tick_farmland(_world: &mut dyn WorldAccess, _pos: BlockPos, _block: Block) {}

pub fn on_farmland_neighbor_change(_world: &mut dyn WorldAccess, _pos: BlockPos, _block: Block) {}
