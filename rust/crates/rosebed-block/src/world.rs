//! PORT-STUB: stands in for `src/world/World.zig`.
//!
//! `block.zig` only ever calls one method on a world: `setBlockWithNotify`
//! (inside the locked chest's `rotAway` random-tick callback), and only names
//! `*World` in the callback field types of [`crate::block::Def`]. This trait is
//! the smallest interface that covers those uses.
//!
//! The real Zig method is `fn setBlockWithNotify(self: *World, pos: BlockPos,
//! id: Block) std.mem.Allocator.Error!void`; Rust allocation failures abort, so
//! the local interface is infallible. Replace this trait with the real
//! `World` port when it exists, and have it return the same error type the
//! rest of the ported world uses.

use rosebed_core::world::block_pos::BlockPos;

use crate::block::Block;

pub trait WorldAccess {
    fn set_block_with_notify(&mut self, pos: BlockPos, block: Block);
}
