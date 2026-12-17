//! PORT-STUB (kept): stands in for `src/world/farming.zig`.
//!
//! The real port lives in `rosebed-block-behavior::farming`, but it is
//! written against that crate's concrete `shims::world::World` and
//! `shims::block::Block`, not this crate's `Block`/`WorldAccess`. Calling it
//! from here would mean copying the whole world state into its shim for every
//! callback. Widening [`WorldAccess`] with the methods it needs is equally
//! blocked: `rosebed-world` and `rosebed-server` already implement the trait
//! and live outside this crate.
//!
//! `block.zig` only takes the addresses of these callbacks for the `crops` and
//! `farmland` entries of the block registry; no block test invokes them. Each
//! function here is a no-op with the same signature as its Zig counterpart
//! (`fn (*World, BlockPos, Block) std.mem.Allocator.Error!void`), and stays
//! so until the world seam is a trait shared with `rosebed-block-behavior`.

use rosebed_core::world::block_pos::BlockPos;

use crate::block::Block;
use crate::world::WorldAccess;

pub fn tick_crops(_world: &mut dyn WorldAccess, _pos: BlockPos, _block: Block) {}

pub fn tick_farmland(_world: &mut dyn WorldAccess, _pos: BlockPos, _block: Block) {}

pub fn on_farmland_neighbor_change(_world: &mut dyn WorldAccess, _pos: BlockPos, _block: Block) {}
