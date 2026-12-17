//! PORT-STUB (kept): stands in for `src/world/random_tick.zig`.
//!
//! The real port lives in `rosebed-block-behavior::random_tick`, but it is
//! written against that crate's concrete `shims::world::World` and
//! `shims::block::Block`, not this crate's `Block`/`WorldAccess`. Calling it
//! from here would mean copying the whole world state into its shim for every
//! callback. Widening [`WorldAccess`] with the methods it needs is equally
//! blocked: `rosebed-world` and `rosebed-server` already implement the trait
//! and live outside this crate.
//!
//! `block.zig` only takes the addresses of these callbacks for several block
//! registry entries; no block test invokes them. Each function here is a
//! no-op with the same signature as its Zig counterpart
//! (`fn (*World, BlockPos, Block) std.mem.Allocator.Error!void`), and stays
//! so until the world seam is a trait shared with `rosebed-block-behavior`.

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
