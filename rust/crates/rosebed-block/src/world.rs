//! PORT-STUB (kept): stands in for `src/world/World.zig`.
//!
//! The real port is `rosebed-world::world::World`, but it depends on this
//! crate (for `Block`, `Stack`, `Def`, ...) and implements [`WorldAccess`]
//! itself, so this crate cannot depend on it without a Cargo cycle.
//!
//! `block.zig` only ever calls one method on a world: `setBlockWithNotify`
//! (inside the locked chest's `rotAway` random-tick callback), and only names
//! `*World` in the callback field types of [`crate::block::Def`]. This trait is
//! the smallest interface that covers those uses. It must stay exactly this
//! small: `rosebed-world` and `rosebed-server` implement it outside this
//! crate and cannot be updated from here.
//!
//! The real Zig method is `fn setBlockWithNotify(self: *World, pos: BlockPos,
//! id: Block) std.mem.Allocator.Error!void`; Rust allocation failures abort, so
//! the local interface is infallible.

use rosebed_core::world::block_pos::BlockPos;

use crate::block::Block;

pub trait WorldAccess {
    fn set_block_with_notify(&mut self, pos: BlockPos, block: Block);
}
